//! Spending the stat points of a character. The editing happens in steps:
//! [start] copies the stats of the character, [change_stat] adds or removes single points,
//! and [apply] makes the result permanent. Nothing is applied until then.
//!
//! The limits of the species depend on the game data, which the backend doesn't have.
//! Callers pass a function which turns the level and species of the character into [CombatLimits].
//! The backend asks for them itself, so they always match the character it just read.

use crate::actor::Actor;
use crate::character::level::calculate_level_from_experience;
use crate::character::limit_breaks::{LimitBreakRule, load_limit_break_rule};
use crate::character::stats::{
    Stat, StatBlock, StatKind, StatLimits, StatValue, available_combat_points,
    available_social_points,
};
use sqlx::{AssertSqlSafe, Pool, Sqlite, SqliteConnection};
use std::fmt;

/// What the game data needs to know to find the species the stats of a character are based on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeciesInfo {
    pub species_api_id: i64,
    pub species_override_for_stats: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatLimits {
    pub strength: StatLimits,
    pub dexterity: StatLimits,
    pub vitality: StatLimits,
    pub special: StatLimits,
    pub insight: StatLimits,
}

/// Everything needed to show the current state of the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatEditView {
    pub character_id: i64,
    pub character_name: String,
    pub level: i64,
    pub species: SpeciesInfo,
    pub stats: StatBlock,
    /// Can be negative if the character lost levels in the meantime.
    pub remaining_points: i64,
    /// The rule of the server the character belongs to.
    pub limit_break_rule: LimitBreakRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatChange {
    Add,
    Subtract,
}

/// Describes why nothing was changed.
#[derive(Debug)]
pub enum StatEditError {
    CharacterNotFound,
    NotYourCharacter,
    /// The editor cannot be opened, the character has no points left.
    NoPointsToSpend {
        kind: StatKind,
    },
    NoPointsLeft,
    LimitBreakTooExpensive {
        required: i64,
        available: i64,
    },
    AtSpeciesMinimum {
        stat: Stat,
    },
    /// Points which have been applied before cannot be taken back.
    AssignedPointsCannotBeRemoved {
        stat: Stat,
    },
    /// The character changed after the editing started, so the edit doesn't fit anymore.
    Outdated,
    Database(sqlx::Error),
}

impl fmt::Display for StatEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatEditError::CharacterNotFound => write!(f, "character not found"),
            StatEditError::NotYourCharacter => write!(f, "the character belongs to someone else"),
            StatEditError::NoPointsToSpend { kind } => {
                write!(f, "no {kind:?} stat points left to spend")
            }
            StatEditError::NoPointsLeft => write!(f, "no stat points left"),
            StatEditError::LimitBreakTooExpensive {
                required,
                available,
            } => write!(
                f,
                "a limit break costs {required} points, only {available} left"
            ),
            StatEditError::AtSpeciesMinimum { stat } => {
                write!(f, "{stat} is already at the minimum of the species")
            }
            StatEditError::AssignedPointsCannotBeRemoved { stat } => {
                write!(f, "the points of {stat} have been applied already")
            }
            StatEditError::Outdated => write!(f, "the character changed while it was edited"),
            StatEditError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for StatEditError {}

impl From<sqlx::Error> for StatEditError {
    fn from(value: sqlx::Error) -> Self {
        StatEditError::Database(value)
    }
}

/// Opens the editor: the edited values are reset to the stats of the character.
pub async fn start(
    database: &Pool<Sqlite>,
    actor: &Actor,
    character_id: i64,
    kind: StatKind,
    limits: impl Fn(i64, &SpeciesInfo) -> CombatLimits,
) -> Result<StatEditView, StatEditError> {
    let mut transaction = database.begin().await?;
    lock_owned_character(&mut transaction, actor, character_id).await?;
    reset_edited_values(&mut transaction, character_id).await?;

    let view = load_view(&mut transaction, character_id, kind, &limits).await?;
    if view.remaining_points <= 0 {
        return Err(StatEditError::NoPointsToSpend { kind });
    }

    transaction.commit().await?;
    Ok(view)
}

/// Adds or removes a single point of the edited stats.
pub async fn change_stat(
    database: &Pool<Sqlite>,
    actor: &Actor,
    character_id: i64,
    stat: Stat,
    change: StatChange,
    limits: impl Fn(i64, &SpeciesInfo) -> CombatLimits,
) -> Result<StatEditView, StatEditError> {
    let mut transaction = database.begin().await?;
    lock_owned_character(&mut transaction, actor, character_id).await?;

    let view = load_view(&mut transaction, character_id, stat.kind(), &limits).await?;
    let value = *view.stats.get(stat);
    match change {
        StatChange::Add => {
            if view.remaining_points <= 0 {
                return Err(StatEditError::NoPointsLeft);
            }

            let required = view.stats.limit_break_cost(stat, view.limit_break_rule);
            if value.edited + 1 > value.limits.max && view.remaining_points < required {
                return Err(StatEditError::LimitBreakTooExpensive {
                    required,
                    available: view.remaining_points,
                });
            }
        }
        StatChange::Subtract => {
            if value.edited <= value.set {
                return Err(if value.edited <= value.limits.min {
                    StatEditError::AtSpeciesMinimum { stat }
                } else {
                    StatEditError::AssignedPointsCannotBeRemoved { stat }
                });
            }
        }
    }

    let new_value = match change {
        StatChange::Add => value.edited + 1,
        StatChange::Subtract => value.edited - 1,
    };
    // The column name comes from an enum, so it is safe to use.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE character SET stat_edit_{} = ? WHERE id = ?",
        column_suffix(stat)
    )))
    .bind(new_value)
    .bind(character_id)
    .execute(&mut *transaction)
    .await?;

    let view = load_view(&mut transaction, character_id, stat.kind(), &limits).await?;
    transaction.commit().await?;
    Ok(view)
}

/// Makes the edited stats the stats of the character.
/// Refuses if they don't fit the character anymore.
pub async fn apply(
    database: &Pool<Sqlite>,
    actor: &Actor,
    character_id: i64,
    kind: StatKind,
    limits: impl Fn(i64, &SpeciesInfo) -> CombatLimits,
) -> Result<(), StatEditError> {
    let mut transaction = database.begin().await?;
    lock_owned_character(&mut transaction, actor, character_id).await?;

    let view = load_view(&mut transaction, character_id, kind, &limits).await?;
    if view.remaining_points < 0 || view.stats.is_any_below_set() {
        return Err(StatEditError::Outdated);
    }

    match kind {
        StatKind::Combat => {
            sqlx::query!(
                "UPDATE character SET \
                    stat_strength = stat_edit_strength, \
                    stat_dexterity = stat_edit_dexterity, \
                    stat_vitality = stat_edit_vitality, \
                    stat_special = stat_edit_special, \
                    stat_insight = stat_edit_insight \
                 WHERE id = ?",
                character_id
            )
            .execute(&mut *transaction)
            .await?;
        }
        StatKind::Social => {
            sqlx::query!(
                "UPDATE character SET \
                    stat_tough = stat_edit_tough, \
                    stat_cool = stat_edit_cool, \
                    stat_beauty = stat_edit_beauty, \
                    stat_cute = stat_edit_cute, \
                    stat_clever = stat_edit_clever \
                 WHERE id = ?",
                character_id
            )
            .execute(&mut *transaction)
            .await?;
        }
    }

    transaction.commit().await?;
    Ok(())
}

/// Nothing is stored for a running edit besides the edited values, which are reset on the next start.
/// This only makes sure the character belongs to the actor.
pub async fn cancel(
    database: &Pool<Sqlite>,
    actor: &Actor,
    character_id: i64,
) -> Result<(), StatEditError> {
    let mut transaction = database.begin().await?;
    lock_owned_character(&mut transaction, actor, character_id).await?;
    Ok(())
}

fn column_suffix(stat: Stat) -> &'static str {
    match stat {
        Stat::Strength => "strength",
        Stat::Dexterity => "dexterity",
        Stat::Vitality => "vitality",
        Stat::Special => "special",
        Stat::Insight => "insight",
        Stat::Tough => "tough",
        Stat::Cool => "cool",
        Stat::Beauty => "beauty",
        Stat::Cute => "cute",
        Stat::Clever => "clever",
    }
}

/// Only the owner may edit a character. Being the first statement of the transaction,
/// the write also makes concurrent calls wait for this one instead of failing.
async fn lock_owned_character(
    connection: &mut SqliteConnection,
    actor: &Actor,
    character_id: i64,
) -> Result<(), StatEditError> {
    let locked = sqlx::query!(
        "UPDATE character SET experience = experience WHERE id = ? AND user_id = ?",
        character_id,
        actor.user_id
    )
    .execute(&mut *connection)
    .await?;

    if locked.rows_affected() > 0 {
        return Ok(());
    }

    let exists = sqlx::query!("SELECT id FROM character WHERE id = ?", character_id)
        .fetch_optional(&mut *connection)
        .await?;
    Err(if exists.is_some() {
        StatEditError::NotYourCharacter
    } else {
        StatEditError::CharacterNotFound
    })
}

async fn reset_edited_values(
    connection: &mut SqliteConnection,
    character_id: i64,
) -> Result<(), StatEditError> {
    sqlx::query!(
        "UPDATE character SET \
            stat_edit_strength = stat_strength, \
            stat_edit_dexterity = stat_dexterity, \
            stat_edit_vitality = stat_vitality, \
            stat_edit_special = stat_special, \
            stat_edit_insight = stat_insight, \
            stat_edit_tough = stat_tough, \
            stat_edit_cool = stat_cool, \
            stat_edit_beauty = stat_beauty, \
            stat_edit_cute = stat_cute, \
            stat_edit_clever = stat_clever \
         WHERE id = ?",
        character_id
    )
    .execute(connection)
    .await?;
    Ok(())
}

fn stat_value(edited: i64, set: i64, limits: StatLimits) -> StatValue {
    StatValue {
        edited,
        set,
        limits,
    }
}

async fn load_view(
    connection: &mut SqliteConnection,
    character_id: i64,
    kind: StatKind,
    limits: &impl Fn(i64, &SpeciesInfo) -> CombatLimits,
) -> Result<StatEditView, StatEditError> {
    let record = sqlx::query!(
        "SELECT guild_id, name, experience, species_api_id, species_override_for_stats, \
                stat_strength, stat_dexterity, stat_vitality, stat_special, stat_insight, \
                stat_edit_strength, stat_edit_dexterity, stat_edit_vitality, stat_edit_special, stat_edit_insight, \
                stat_tough, stat_cool, stat_beauty, stat_cute, stat_clever, \
                stat_edit_tough, stat_edit_cool, stat_edit_beauty, stat_edit_cute, stat_edit_clever \
         FROM character WHERE id = ?",
        character_id
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(StatEditError::CharacterNotFound)?;
    let limit_break_rule = load_limit_break_rule(connection, record.guild_id).await?;

    let level = calculate_level_from_experience(record.experience);
    let species = SpeciesInfo {
        species_api_id: record.species_api_id,
        species_override_for_stats: record.species_override_for_stats,
    };

    let (stats, available_points) = match kind {
        StatKind::Combat => {
            let limits = limits(level, &species);
            let stats = StatBlock::new(
                kind,
                [
                    stat_value(
                        record.stat_edit_strength,
                        record.stat_strength,
                        limits.strength,
                    ),
                    stat_value(
                        record.stat_edit_dexterity,
                        record.stat_dexterity,
                        limits.dexterity,
                    ),
                    stat_value(
                        record.stat_edit_vitality,
                        record.stat_vitality,
                        limits.vitality,
                    ),
                    stat_value(
                        record.stat_edit_special,
                        record.stat_special,
                        limits.special,
                    ),
                    stat_value(
                        record.stat_edit_insight,
                        record.stat_insight,
                        limits.insight,
                    ),
                ],
            );
            (stats, available_combat_points(level))
        }
        StatKind::Social => {
            let social = StatLimits::SOCIAL;
            let stats = StatBlock::new(
                kind,
                [
                    stat_value(record.stat_edit_tough, record.stat_tough, social),
                    stat_value(record.stat_edit_cool, record.stat_cool, social),
                    stat_value(record.stat_edit_beauty, record.stat_beauty, social),
                    stat_value(record.stat_edit_cute, record.stat_cute, social),
                    stat_value(record.stat_edit_clever, record.stat_clever, social),
                ],
            );
            (stats, available_social_points(level))
        }
    };

    let remaining_points = available_points - stats.invested_points(limit_break_rule);

    Ok(StatEditView {
        character_id,
        character_name: record.name,
        level,
        species,
        stats,
        remaining_points,
        limit_break_rule,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::settings::set_limit_break_rule;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const USER_ID: i64 = 500;
    const OTHER_USER_ID: i64 = 600;
    const CHARACTER_ID: i64 = 400;

    fn owner() -> Actor {
        Actor {
            user_id: USER_ID,
            is_gm: false,
        }
    }

    fn stranger() -> Actor {
        Actor {
            user_id: OTHER_USER_ID,
            is_gm: false,
        }
    }

    /// Every combat stat goes from 1 to 5, like a basic species.
    fn limits(_level: i64, _species: &SpeciesInfo) -> CombatLimits {
        let limits = StatLimits { min: 1, max: 5 };
        CombatLimits {
            strength: limits,
            dexterity: limits,
            vitality: limits,
            special: limits,
            insight: limits,
        }
    }

    /// Creates a level 1 character. All stats start at 1, which are 4 free combat and 4 free social points.
    async fn create_fixture(db: &Pool<Sqlite>, experience: i64) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, ?, 'Ash', 0, 0, ?)",
            CHARACTER_ID,
            USER_ID,
            GUILD_ID,
            experience
        )
        .execute(db)
        .await?;
        Ok(())
    }

    /// Sets the strength on the character, and the edited strength as if the editor was started afterwards.
    async fn set_strength(db: &Pool<Sqlite>, strength: i64) -> TestResult {
        sqlx::query!(
            "UPDATE character SET stat_strength = ?, stat_edit_strength = ? WHERE id = ?",
            strength,
            strength,
            CHARACTER_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    /// Returns the strength of the character and its edited strength.
    async fn strength(db: &Pool<Sqlite>) -> Result<(i64, i64), sqlx::Error> {
        let record = sqlx::query!(
            "SELECT stat_strength, stat_edit_strength FROM character WHERE id = ?",
            CHARACTER_ID
        )
        .fetch_one(db)
        .await?;
        Ok((record.stat_strength, record.stat_edit_strength))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn start_resets_the_edited_values(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        sqlx::query!(
            "UPDATE character SET stat_edit_strength = 4 WHERE id = ?",
            CHARACTER_ID
        )
        .execute(&db)
        .await?;

        let view = start(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await?;

        assert_eq!("Ash", view.character_name);
        assert_eq!(1, view.level);
        assert_eq!(4, view.remaining_points);
        assert_eq!(LimitBreakRule::SharedBetweenStats, view.limit_break_rule);
        assert_eq!(1, view.stats.get(Stat::Strength).edited);
        assert_eq!((1, 1), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn start_refuses_a_character_without_points_and_changes_nothing(
        db: Pool<Sqlite>,
    ) -> TestResult {
        create_fixture(&db, 0).await?;
        // 4 invested points use up everything a level 1 character has.
        sqlx::query!(
            "UPDATE character SET stat_strength = 5, stat_edit_strength = 2 WHERE id = ?",
            CHARACTER_ID
        )
        .execute(&db)
        .await?;

        let result = start(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await;

        assert!(matches!(
            result,
            Err(StatEditError::NoPointsToSpend {
                kind: StatKind::Combat
            })
        ));
        // The reset has been rolled back as well.
        assert_eq!((5, 2), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn social_points_depend_on_the_rank(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;

        let view = start(&db, &owner(), CHARACTER_ID, StatKind::Social, limits).await?;

        assert_eq!(4, view.remaining_points);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn adding_a_point_only_changes_the_edited_value(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;

        let view = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Add,
            limits,
        )
        .await?;

        assert_eq!(2, view.stats.get(Stat::Strength).edited);
        assert_eq!(1, view.stats.get(Stat::Strength).set);
        assert_eq!(3, view.remaining_points);
        assert_eq!((1, 2), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_point_can_be_taken_back_before_applying(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Add,
            limits,
        )
        .await?;

        let view = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Subtract,
            limits,
        )
        .await?;

        assert_eq!(1, view.stats.get(Stat::Strength).edited);
        assert_eq!(4, view.remaining_points);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn adding_needs_remaining_points(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        set_strength(&db, 5).await?;

        let result = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Dexterity,
            StatChange::Add,
            limits,
        )
        .await;

        assert!(matches!(result, Err(StatEditError::NoPointsLeft)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn limit_breaks_need_enough_points(db: Pool<Sqlite>) -> TestResult {
        // Level 2 has 5 points. Strength at its maximum of 5 uses 4, so one is left.
        create_fixture(&db, 100).await?;
        set_strength(&db, 5).await?;

        let result = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Add,
            limits,
        )
        .await;

        assert!(matches!(
            result,
            Err(StatEditError::LimitBreakTooExpensive {
                required: 2,
                available: 1
            })
        ));
        assert_eq!((5, 5), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn limit_breaks_are_possible_with_enough_points(db: Pool<Sqlite>) -> TestResult {
        // Level 4 has 7 points. Strength at its maximum uses 4, leaving 3 for a break which costs 2.
        create_fixture(&db, 300).await?;
        set_strength(&db, 5).await?;

        let view = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Add,
            limits,
        )
        .await?;

        assert_eq!(6, view.stats.get(Stat::Strength).edited);
        assert_eq!(1, view.remaining_points);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn limit_breaks_follow_the_rule_of_the_server(db: Pool<Sqlite>) -> TestResult {
        // Level 9 has 12 points. Strength 6 uses 5 + 1 and dexterity 5 uses 4, so 2 are left.
        create_fixture(&db, 800).await?;
        set_strength(&db, 6).await?;
        sqlx::query!(
            "UPDATE character SET stat_dexterity = 5, stat_edit_dexterity = 5 WHERE id = ?",
            CHARACTER_ID
        )
        .execute(&db)
        .await?;
        let actor = owner();
        let limit_break =
            |stat| change_stat(&db, &actor, CHARACTER_ID, stat, StatChange::Add, limits);

        assert!(matches!(
            limit_break(Stat::Dexterity).await,
            Err(StatEditError::LimitBreakTooExpensive {
                required: 3,
                available: 2
            })
        ));

        set_limit_break_rule(&db, GUILD_ID, LimitBreakRule::PerStat).await?;
        // The second limit break of strength still costs more than the first one of dexterity.
        assert!(matches!(
            limit_break(Stat::Strength).await,
            Err(StatEditError::LimitBreakTooExpensive {
                required: 3,
                available: 2
            })
        ));
        let view = limit_break(Stat::Dexterity).await?;
        assert_eq!(6, view.stats.get(Stat::Dexterity).edited);
        assert_eq!(0, view.remaining_points);

        apply(&db, &actor, CHARACTER_ID, StatKind::Combat, limits).await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn applied_points_cannot_be_removed(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        set_strength(&db, 3).await?;

        let result = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Subtract,
            limits,
        )
        .await;
        assert!(matches!(
            result,
            Err(StatEditError::AssignedPointsCannotBeRemoved {
                stat: Stat::Strength
            })
        ));

        let result = change_stat(
            &db,
            &owner(),
            CHARACTER_ID,
            Stat::Dexterity,
            StatChange::Subtract,
            limits,
        )
        .await;
        assert!(matches!(
            result,
            Err(StatEditError::AtSpeciesMinimum {
                stat: Stat::Dexterity
            })
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_the_owner_may_edit(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;

        let started = start(&db, &stranger(), CHARACTER_ID, StatKind::Combat, limits).await;
        let changed = change_stat(
            &db,
            &stranger(),
            CHARACTER_ID,
            Stat::Strength,
            StatChange::Add,
            limits,
        )
        .await;
        let applied = apply(&db, &stranger(), CHARACTER_ID, StatKind::Combat, limits).await;
        let cancelled = cancel(&db, &stranger(), CHARACTER_ID).await;

        assert!(matches!(started, Err(StatEditError::NotYourCharacter)));
        assert!(matches!(changed, Err(StatEditError::NotYourCharacter)));
        assert!(matches!(applied, Err(StatEditError::NotYourCharacter)));
        assert!(matches!(cancelled, Err(StatEditError::NotYourCharacter)));
        assert_eq!((1, 1), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_characters_are_reported(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;

        let result = start(&db, &owner(), 999, StatKind::Combat, limits).await;

        assert!(matches!(result, Err(StatEditError::CharacterNotFound)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn applying_makes_the_edited_values_permanent(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        start(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await?;
        for _ in 0..2 {
            change_stat(
                &db,
                &owner(),
                CHARACTER_ID,
                Stat::Strength,
                StatChange::Add,
                limits,
            )
            .await?;
        }

        apply(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await?;

        assert_eq!((3, 3), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn applying_refuses_values_below_the_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        start(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await?;
        // Someone raised the dexterity of the character in the meantime.
        sqlx::query!(
            "UPDATE character SET stat_dexterity = 3 WHERE id = ?",
            CHARACTER_ID
        )
        .execute(&db)
        .await?;

        let result = apply(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await;

        assert!(matches!(result, Err(StatEditError::Outdated)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn applying_refuses_more_points_than_available(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        // 8 invested points, but a level 1 character only has 4.
        sqlx::query!(
            "UPDATE character SET stat_edit_strength = 5, stat_edit_dexterity = 5 WHERE id = ?",
            CHARACTER_ID
        )
        .execute(&db)
        .await?;

        let result = apply(&db, &owner(), CHARACTER_ID, StatKind::Combat, limits).await;

        assert!(matches!(result, Err(StatEditError::Outdated)));
        assert_eq!((1, 5), strength(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_additions_cannot_overspend(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, 0).await?;
        // Strength 4 uses 3 of 4 points, so exactly one more point is available.
        set_strength(&db, 4).await?;
        let actor = owner();

        let (first, second) = tokio::join!(
            change_stat(
                &db,
                &actor,
                CHARACTER_ID,
                Stat::Dexterity,
                StatChange::Add,
                limits
            ),
            change_stat(
                &db,
                &actor,
                CHARACTER_ID,
                Stat::Vitality,
                StatChange::Add,
                limits
            ),
        );

        assert_eq!(
            1,
            [first.is_ok(), second.is_ok()]
                .iter()
                .filter(|ok| **ok)
                .count()
        );
        // Both started at 1, so exactly one of them has been raised.
        let record = sqlx::query!(
            "SELECT stat_edit_dexterity, stat_edit_vitality FROM character WHERE id = ?",
            CHARACTER_ID
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(3, record.stat_edit_dexterity + record.stat_edit_vitality);
        Ok(())
    }
}
