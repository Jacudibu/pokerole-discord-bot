//! How many characters a player may have on a server.

use sqlx::{Pool, Sqlite};
use std::fmt;

/// How the total level of all active characters of a player turns into character slots.
/// The values are stored in the database, so they must not change.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SlotFormula {
    /// 1 slot, plus one every 5 levels.
    #[default]
    EveryFiveLevels = 1,
    /// 2 slots, plus one at level 5, level 10 and every 10 levels from there on.
    TwoThenEveryTenLevels = 2,
}

impl SlotFormula {
    fn from_database(value: i64) -> Option<Self> {
        [Self::EveryFiveLevels, Self::TwoThenEveryTenLevels]
            .into_iter()
            .find(|x| *x as i64 == value)
    }

    pub fn slots(self, total_level: i64) -> i64 {
        match self {
            Self::EveryFiveLevels => 1 + total_level / 5,
            Self::TwoThenEveryTenLevels => 2 + i64::from(total_level >= 5) + total_level / 10,
        }
    }
}

/// The slots gained through levels plus the ones which were rewarded.
/// Unknown servers use the default formula, unknown users have no rewarded slots.
pub(super) async fn load_character_slots(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
    total_level: i64,
) -> Result<i64, sqlx::Error> {
    let formula = sqlx::query!(
        "SELECT character_slot_formula FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await?
    .and_then(|x| SlotFormula::from_database(x.character_slot_formula))
    .unwrap_or_default();

    let bonus = sqlx::query!(
        "SELECT bonus_character_slots FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
        user_id,
        guild_id
    )
    .fetch_optional(database)
    .await?
    .map_or(0, |x| x.bonus_character_slots);

    Ok(formula.slots(total_level) + bonus)
}

#[derive(Debug, PartialEq)]
pub struct RewardedSlots {
    /// Negative if slots were taken away.
    pub amount: i64,
    /// All slots the user has been rewarded with so far.
    pub total_bonus: i64,
}

/// Describes why no slots were rewarded. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum RewardSlotsError {
    /// Only rewarded slots can be taken away again.
    NotEnoughBonusSlots {
        available: i64,
    },
    UserNotFound {
        user_id: i64,
        guild_id: i64,
    },
    Database(sqlx::Error),
}

impl fmt::Display for RewardSlotsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RewardSlotsError::NotEnoughBonusSlots { available } => {
                write!(f, "only {available} rewarded slots can be taken away")
            }
            RewardSlotsError::UserNotFound { user_id, guild_id } => {
                write!(f, "user {user_id} not found in guild {guild_id}")
            }
            RewardSlotsError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for RewardSlotsError {}

impl From<sqlx::Error> for RewardSlotsError {
    fn from(value: sqlx::Error) -> Self {
        RewardSlotsError::Database(value)
    }
}

/// Adds character slots to a user. A negative amount takes rewarded slots away again.
pub async fn reward_character_slots(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
    amount: i64,
) -> Result<RewardedSlots, RewardSlotsError> {
    // Added and checked in SQL, so a concurrent change can't be overwritten.
    let updated = sqlx::query!(
        "UPDATE user_in_guild SET bonus_character_slots = bonus_character_slots + ? \
         WHERE user_id = ? AND guild_id = ? AND bonus_character_slots + ? >= 0 \
         RETURNING bonus_character_slots",
        amount,
        user_id,
        guild_id,
        amount
    )
    .fetch_optional(database)
    .await?;

    if let Some(record) = updated {
        return Ok(RewardedSlots {
            amount,
            total_bonus: record.bonus_character_slots,
        });
    }

    let existing = sqlx::query!(
        "SELECT bonus_character_slots FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
        user_id,
        guild_id
    )
    .fetch_optional(database)
    .await?;
    Err(match existing {
        Some(record) => RewardSlotsError::NotEnoughBonusSlots {
            available: record.bonus_character_slots,
        },
        None => RewardSlotsError::UserNotFound { user_id, guild_id },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::settings::set_character_slot_formula;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const USER_ID: i64 = 500;

    async fn create_user(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO user_in_guild (user_id, guild_id) VALUES (?, ?)",
            USER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn assert_slots(formula: SlotFormula, expected: &[(i64, i64)]) {
        for (level, slots) in expected {
            assert_eq!(*slots, formula.slots(*level), "at level {level}");
        }
    }

    #[test]
    fn every_five_levels() {
        assert_slots(
            SlotFormula::EveryFiveLevels,
            &[(0, 1), (4, 1), (5, 2), (9, 2), (10, 3), (15, 4)],
        );
    }

    #[test]
    fn two_then_every_ten_levels() {
        assert_slots(
            SlotFormula::TwoThenEveryTenLevels,
            &[
                (0, 2),
                (4, 2),
                (5, 3),
                (9, 3),
                (10, 4),
                (19, 4),
                (20, 5),
                (29, 5),
                (30, 6),
            ],
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn slots_use_the_formula_of_the_server_and_rewards(db: Pool<Sqlite>) -> TestResult {
        create_user(&db).await?;
        assert_eq!(2, load_character_slots(&db, GUILD_ID, USER_ID, 5).await?);

        set_character_slot_formula(&db, GUILD_ID, SlotFormula::TwoThenEveryTenLevels).await?;
        assert_eq!(3, load_character_slots(&db, GUILD_ID, USER_ID, 5).await?);

        reward_character_slots(&db, GUILD_ID, USER_ID, 2).await?;
        assert_eq!(5, load_character_slots(&db, GUILD_ID, USER_ID, 5).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_rewarded_slots_can_be_taken_away(db: Pool<Sqlite>) -> TestResult {
        create_user(&db).await?;
        reward_character_slots(&db, GUILD_ID, USER_ID, 2).await?;

        assert_eq!(
            RewardedSlots {
                amount: -1,
                total_bonus: 1,
            },
            reward_character_slots(&db, GUILD_ID, USER_ID, -1).await?
        );
        assert!(matches!(
            reward_character_slots(&db, GUILD_ID, USER_ID, -2).await,
            Err(RewardSlotsError::NotEnoughBonusSlots { available: 1 })
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_users_are_reported(db: Pool<Sqlite>) -> TestResult {
        assert!(matches!(
            reward_character_slots(&db, GUILD_ID, USER_ID, 1).await,
            Err(RewardSlotsError::UserNotFound { .. })
        ));
        Ok(())
    }
}
