use crate::character::CharacterRef;
use sqlx::{AssertSqlSafe, Pool, Sqlite};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TeraType {
    Normal,
    Fighting,
    Flying,
    Poison,
    Ground,
    Rock,
    Bug,
    Ghost,
    Steel,
    Fire,
    Water,
    Grass,
    Electric,
    Psychic,
    Ice,
    Dragon,
    Dark,
    Fairy,
}

impl TeraType {
    /// The suffix of the `tera_unlocked_` and `tera_used_` columns.
    pub(crate) fn column_suffix(self) -> &'static str {
        match self {
            TeraType::Normal => "normal",
            TeraType::Fighting => "fighting",
            TeraType::Flying => "flying",
            TeraType::Poison => "poison",
            TeraType::Ground => "ground",
            TeraType::Rock => "rock",
            TeraType::Bug => "bug",
            TeraType::Ghost => "ghost",
            TeraType::Steel => "steel",
            TeraType::Fire => "fire",
            TeraType::Water => "water",
            TeraType::Grass => "grass",
            TeraType::Electric => "electric",
            TeraType::Psychic => "psychic",
            TeraType::Ice => "ice",
            TeraType::Dragon => "dragon",
            TeraType::Dark => "dark",
            TeraType::Fairy => "fairy",
        }
    }
}

pub struct UseTerastallizationRequest {
    pub character_id: i64,
    /// The user the character belongs to.
    pub character_user_id: i64,
    pub character_name: String,
    pub tera_type: TeraType,
}

#[derive(Debug, PartialEq)]
pub struct UsedTerastallization {
    pub character_name: String,
    pub tera_type: TeraType,
}

/// Describes why no charge was used. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum UseTerastallizationError {
    /// The character belongs to someone else.
    NotYourCharacter {
        character_name: String,
    },
    NoChargesLeft {
        character_name: String,
        tera_type: TeraType,
    },
    CharacterNotFound {
        character_name: String,
    },
    Database(sqlx::Error),
}

impl fmt::Display for UseTerastallizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UseTerastallizationError::NotYourCharacter { character_name } => {
                write!(f, "the character {character_name} belongs to someone else")
            }
            UseTerastallizationError::NoChargesLeft {
                character_name,
                tera_type,
            } => write!(f, "{character_name} has no {tera_type:?} charges left"),
            UseTerastallizationError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            UseTerastallizationError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for UseTerastallizationError {}

impl From<sqlx::Error> for UseTerastallizationError {
    fn from(value: sqlx::Error) -> Self {
        UseTerastallizationError::Database(value)
    }
}

/// Uses up one of the character's charges of the given type.
pub async fn use_terastallization(
    database: &Pool<Sqlite>,
    user_id: i64,
    request: UseTerastallizationRequest,
) -> Result<UsedTerastallization, UseTerastallizationError> {
    if request.character_user_id != user_id {
        return Err(UseTerastallizationError::NotYourCharacter {
            character_name: request.character_name,
        });
    }

    // Check and update in one statement, so no charge can be used twice.
    // The column names come from an enum, so they are safe to use.
    let suffix = request.tera_type.column_suffix();
    let used = sqlx::query(AssertSqlSafe(format!(
        "UPDATE character SET tera_used_{suffix} = tera_used_{suffix} + 1 \
         WHERE id = ? AND tera_used_{suffix} < tera_unlocked_{suffix}"
    )))
    .bind(request.character_id)
    .execute(database)
    .await?;

    if used.rows_affected() == 0 {
        let character = sqlx::query!(
            "SELECT id FROM character WHERE id = ?",
            request.character_id
        )
        .fetch_optional(database)
        .await?;

        return Err(match character {
            Some(_) => UseTerastallizationError::NoChargesLeft {
                character_name: request.character_name,
                tera_type: request.tera_type,
            },
            None => UseTerastallizationError::CharacterNotFound {
                character_name: request.character_name,
            },
        });
    }

    Ok(UsedTerastallization {
        character_name: request.character_name,
        tera_type: request.tera_type,
    })
}

/// Describes why no charge was unlocked. Nothing has been changed in any of these cases,
/// except possibly for [UnlockTerastallizationError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum UnlockTerastallizationError {
    CharacterNotFound { character_name: String },
    Database(sqlx::Error),
}

impl fmt::Display for UnlockTerastallizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnlockTerastallizationError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            UnlockTerastallizationError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for UnlockTerastallizationError {}

impl From<sqlx::Error> for UnlockTerastallizationError {
    fn from(value: sqlx::Error) -> Self {
        UnlockTerastallizationError::Database(value)
    }
}

/// Unlocks one more charge of the given type for all of the characters.
/// Either all of it happens or nothing does.
pub async fn unlock_terastallization(
    database: &Pool<Sqlite>,
    characters: Vec<CharacterRef>,
    tera_type: TeraType,
) -> Result<(), UnlockTerastallizationError> {
    let suffix = tera_type.column_suffix();
    let mut transaction = database.begin().await?;
    for character in characters {
        // Adding in the statement itself keeps concurrent unlocks from overwriting each other.
        // The column names come from an enum, so they are safe to use.
        let unlocked = sqlx::query(AssertSqlSafe(format!(
            "UPDATE character SET tera_unlocked_{suffix} = tera_unlocked_{suffix} + 1 WHERE id = ?"
        )))
        .bind(character.id)
        .execute(&mut *transaction)
        .await?;

        if unlocked.rows_affected() == 0 {
            return Err(UnlockTerastallizationError::CharacterNotFound {
                character_name: character.name,
            });
        }
    }
    transaction.commit().await?;

    Ok(())
}

/// Gives every character all of their unlocked charges back.
/// Returns the ids of the characters which aren't retired, as their posts show the charges.
pub async fn reset_terastallization_charges(
    database: &Pool<Sqlite>,
) -> Result<Vec<i64>, sqlx::Error> {
    let records = sqlx::query!(
        "UPDATE character SET \
         tera_used_normal = 0, \
         tera_used_fighting = 0, \
         tera_used_flying = 0, \
         tera_used_poison = 0, \
         tera_used_ground = 0, \
         tera_used_rock = 0, \
         tera_used_bug = 0, \
         tera_used_ghost = 0, \
         tera_used_steel = 0, \
         tera_used_fire = 0, \
         tera_used_water = 0, \
         tera_used_grass = 0, \
         tera_used_electric = 0, \
         tera_used_psychic = 0, \
         tera_used_ice = 0, \
         tera_used_dragon = 0, \
         tera_used_dark = 0, \
         tera_used_fairy = 0 \
         RETURNING id, is_retired"
    )
    .fetch_all(database)
    .await?;

    Ok(records
        .into_iter()
        .filter(|record| !record.is_retired)
        .map(|record| record.id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const USER_ID: i64 = 500;
    const OTHER_USER_ID: i64 = 600;
    const CHARACTER_ID: i64 = 400;
    const SECOND_CHARACTER_ID: i64 = 401;

    const ALL_TYPES: [TeraType; 18] = [
        TeraType::Normal,
        TeraType::Fighting,
        TeraType::Flying,
        TeraType::Poison,
        TeraType::Ground,
        TeraType::Rock,
        TeraType::Bug,
        TeraType::Ghost,
        TeraType::Steel,
        TeraType::Fire,
        TeraType::Water,
        TeraType::Grass,
        TeraType::Electric,
        TeraType::Psychic,
        TeraType::Ice,
        TeraType::Dragon,
        TeraType::Dark,
        TeraType::Fairy,
    ];

    // These fixtures don't depend on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, tera_unlocked_fire) VALUES (?, ?, 100, 'Ash', 0, 0, 0, 1)",
            CHARACTER_ID,
            USER_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn request(tera_type: TeraType) -> UseTerastallizationRequest {
        UseTerastallizationRequest {
            character_id: CHARACTER_ID,
            character_user_id: USER_ID,
            character_name: "Ash".into(),
            tera_type,
        }
    }

    /// Returns the used charges of the given type.
    async fn used_charges(db: &Pool<Sqlite>, tera_type: TeraType) -> Result<i64, sqlx::Error> {
        let suffix = tera_type.column_suffix();
        let (used,): (i64,) = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT tera_used_{suffix} FROM character WHERE id = ?"
        )))
        .bind(CHARACTER_ID)
        .fetch_one(db)
        .await?;
        Ok(used)
    }

    /// Returns the unlocked charges of the given type.
    async fn unlocked_charges(
        db: &Pool<Sqlite>,
        character_id: i64,
        tera_type: TeraType,
    ) -> Result<i64, sqlx::Error> {
        let suffix = tera_type.column_suffix();
        let (unlocked,): (i64,) = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT tera_unlocked_{suffix} FROM character WHERE id = ?"
        )))
        .bind(character_id)
        .fetch_one(db)
        .await?;
        Ok(unlocked)
    }

    fn character(id: i64, name: &str) -> CharacterRef {
        CharacterRef {
            id,
            name: name.into(),
        }
    }

    async fn create_second_character(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, 100, 'Gary', 0, 0, 0)",
            SECOND_CHARACTER_ID,
            USER_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn uses_a_charge(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = use_terastallization(&db, USER_ID, request(TeraType::Fire)).await?;

        assert_eq!(
            UsedTerastallization {
                character_name: "Ash".into(),
                tera_type: TeraType::Fire,
            },
            result
        );
        assert_eq!(1, used_charges(&db, TeraType::Fire).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_calls_cannot_use_the_same_charge(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            use_terastallization(&db, USER_ID, request(TeraType::Fire)),
            use_terastallization(&db, USER_ID, request(TeraType::Fire)),
        );

        let (succeeded, failed): (Vec<_>, Vec<_>) =
            [first, second].into_iter().partition(Result::is_ok);
        assert_eq!(1, succeeded.len());
        assert!(matches!(
            failed.as_slice(),
            [Err(UseTerastallizationError::NoChargesLeft { .. })]
        ));
        assert_eq!(1, used_charges(&db, TeraType::Fire).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn every_type_without_charges_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        for tera_type in ALL_TYPES.into_iter().filter(|x| *x != TeraType::Fire) {
            let result = use_terastallization(&db, USER_ID, request(tera_type)).await;

            assert!(matches!(
                result,
                Err(UseTerastallizationError::NoChargesLeft { .. })
            ));
            assert_eq!(0, used_charges(&db, tera_type).await?);
        }
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_use_someone_elses_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = use_terastallization(&db, OTHER_USER_ID, request(TeraType::Fire)).await;

        assert!(matches!(
            result,
            Err(UseTerastallizationError::NotYourCharacter { .. })
        ));
        assert_eq!(0, used_charges(&db, TeraType::Fire).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_is_reported(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let mut request = request(TeraType::Fire);
        request.character_id += 1;

        let result = use_terastallization(&db, USER_ID, request).await;

        assert!(matches!(
            result,
            Err(UseTerastallizationError::CharacterNotFound { .. })
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unlocks_a_charge_for_every_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        create_second_character(&db).await?;
        let characters = vec![
            character(CHARACTER_ID, "Ash"),
            character(SECOND_CHARACTER_ID, "Gary"),
        ];

        unlock_terastallization(&db, characters, TeraType::Fire).await?;

        assert_eq!(
            2,
            unlocked_charges(&db, CHARACTER_ID, TeraType::Fire).await?
        );
        assert_eq!(
            1,
            unlocked_charges(&db, SECOND_CHARACTER_ID, TeraType::Fire).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn every_type_can_be_unlocked(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        for tera_type in ALL_TYPES {
            unlock_terastallization(&db, vec![character(CHARACTER_ID, "Ash")], tera_type).await?;
        }

        for tera_type in ALL_TYPES {
            let expected = if tera_type == TeraType::Fire { 2 } else { 1 };
            assert_eq!(
                expected,
                unlocked_charges(&db, CHARACTER_ID, tera_type).await?
            );
        }
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_unlocks_are_all_applied(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            unlock_terastallization(&db, vec![character(CHARACTER_ID, "Ash")], TeraType::Fire),
            unlock_terastallization(&db, vec![character(CHARACTER_ID, "Ash")], TeraType::Fire),
        );
        first?;
        second?;

        assert_eq!(
            3,
            unlocked_charges(&db, CHARACTER_ID, TeraType::Fire).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unlocking_for_a_missing_character_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let characters = vec![character(CHARACTER_ID, "Ash"), character(999, "Nobody")];

        let result = unlock_terastallization(&db, characters, TeraType::Fire).await;

        assert!(matches!(
            result,
            Err(UnlockTerastallizationError::CharacterNotFound { character_name })
                if character_name == "Nobody"
        ));
        assert_eq!(
            1,
            unlocked_charges(&db, CHARACTER_ID, TeraType::Fire).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reset_returns_used_charges_and_lists_active_characters(
        db: Pool<Sqlite>,
    ) -> TestResult {
        create_fixture(&db).await?;
        create_second_character(&db).await?;
        use_terastallization(&db, USER_ID, request(TeraType::Fire)).await?;
        sqlx::query!(
            "UPDATE character SET is_retired = true WHERE id = ?",
            SECOND_CHARACTER_ID
        )
        .execute(&db)
        .await?;

        let result = reset_terastallization_charges(&db).await?;

        assert_eq!(vec![CHARACTER_ID], result);
        assert_eq!(0, used_charges(&db, TeraType::Fire).await?);
        assert_eq!(
            1,
            unlocked_charges(&db, CHARACTER_ID, TeraType::Fire).await?
        );
        Ok(())
    }
}
