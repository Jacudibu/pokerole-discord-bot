use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct UseGmExperienceRequest {
    pub guild_id: i64,
    pub character_id: i64,
    /// The user the receiving character belongs to.
    pub character_user_id: i64,
    pub character_name: String,
    pub amount: i64,
}

#[derive(Debug, PartialEq)]
pub struct UsedGmExperience {
    pub character_name: String,
    pub amount: i64,
    pub old_experience: i64,
    pub new_experience: i64,
}

/// Describes why no GM experience was used. Nothing has been changed in any of these cases,
/// except possibly for [UseGmExperienceError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum UseGmExperienceError {
    /// The receiving character belongs to someone else.
    NotYourCharacter {
        character_name: String,
    },
    NotEnoughGmExperience {
        requested: i64,
        available: i64,
    },
    UserNotFound {
        user_id: i64,
        guild_id: i64,
    },
    CharacterNotFound {
        character_name: String,
    },
    Database(sqlx::Error),
}

impl fmt::Display for UseGmExperienceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UseGmExperienceError::NotYourCharacter { character_name } => {
                write!(f, "the character {character_name} belongs to someone else")
            }
            UseGmExperienceError::NotEnoughGmExperience {
                requested,
                available,
            } => write!(
                f,
                "not enough GM experience: {requested} requested, {available} available"
            ),
            UseGmExperienceError::UserNotFound { user_id, guild_id } => {
                write!(f, "user {user_id} not found in guild {guild_id}")
            }
            UseGmExperienceError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            UseGmExperienceError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for UseGmExperienceError {}

impl From<sqlx::Error> for UseGmExperienceError {
    fn from(value: sqlx::Error) -> Self {
        UseGmExperienceError::Database(value)
    }
}

/// Moves GM experience of a user to one of their characters.
pub async fn use_gm_experience(
    database: &Pool<Sqlite>,
    user_id: i64,
    request: UseGmExperienceRequest,
) -> Result<UsedGmExperience, UseGmExperienceError> {
    if request.character_user_id != user_id {
        return Err(UseGmExperienceError::NotYourCharacter {
            character_name: request.character_name,
        });
    }

    let mut transaction = database.begin().await?;

    // Check and update in one statement. Being the first statement of the transaction,
    // it also makes concurrent calls wait for this one instead of failing.
    let spent = sqlx::query!(
        "UPDATE user_in_guild SET gm_experience = gm_experience - ? \
         WHERE user_id = ? AND guild_id = ? AND gm_experience >= ?",
        request.amount,
        user_id,
        request.guild_id,
        request.amount
    )
    .execute(&mut *transaction)
    .await?;

    if spent.rows_affected() == 0 {
        let record = sqlx::query!(
            "SELECT gm_experience FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
            user_id,
            request.guild_id
        )
        .fetch_optional(&mut *transaction)
        .await?;

        return Err(match record {
            Some(record) => UseGmExperienceError::NotEnoughGmExperience {
                requested: request.amount,
                available: record.gm_experience,
            },
            None => UseGmExperienceError::UserNotFound {
                user_id,
                guild_id: request.guild_id,
            },
        });
    }

    let rewarded = sqlx::query!(
        "UPDATE character SET experience = experience + ? WHERE id = ?",
        request.amount,
        request.character_id
    )
    .execute(&mut *transaction)
    .await?;
    if rewarded.rows_affected() == 0 {
        // Dropping the transaction rolls the spent GM experience back.
        return Err(UseGmExperienceError::CharacterNotFound {
            character_name: request.character_name,
        });
    }

    let new_experience = sqlx::query!(
        "SELECT experience FROM character WHERE id = ?",
        request.character_id
    )
    .fetch_one(&mut *transaction)
    .await?
    .experience;
    transaction.commit().await?;

    Ok(UsedGmExperience {
        character_name: request.character_name,
        amount: request.amount,
        old_experience: new_experience - request.amount,
        new_experience,
    })
}

#[derive(Debug, PartialEq)]
pub struct StoredGmExperience {
    pub amount: i64,
}

/// Describes why no GM experience was stored. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum StoreGmExperienceError {
    UserNotFound { user_id: i64, guild_id: i64 },
    Database(sqlx::Error),
}

impl fmt::Display for StoreGmExperienceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreGmExperienceError::UserNotFound { user_id, guild_id } => {
                write!(f, "user {user_id} not found in guild {guild_id}")
            }
            StoreGmExperienceError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for StoreGmExperienceError {}

impl From<sqlx::Error> for StoreGmExperienceError {
    fn from(value: sqlx::Error) -> Self {
        StoreGmExperienceError::Database(value)
    }
}

/// Adds GM experience to a user.
pub async fn store_gm_experience(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
    amount: i64,
) -> Result<StoredGmExperience, StoreGmExperienceError> {
    // Added in SQL, so a concurrent change of the balance can't be overwritten.
    let stored = sqlx::query!(
        "UPDATE user_in_guild SET gm_experience = gm_experience + ? \
         WHERE user_id = ? AND guild_id = ?",
        amount,
        user_id,
        guild_id
    )
    .execute(database)
    .await?;

    if stored.rows_affected() == 0 {
        return Err(StoreGmExperienceError::UserNotFound { user_id, guild_id });
    }

    Ok(StoredGmExperience { amount })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const USER_ID: i64 = 500;
    const OTHER_USER_ID: i64 = 600;
    const CHARACTER_ID: i64 = 400;
    const GM_EXPERIENCE: i64 = 10;
    const EXPERIENCE: i64 = 50;

    // These fixtures don't depend on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO user_in_guild (user_id, guild_id, gm_experience) VALUES (?, ?, ?)",
            USER_ID,
            GUILD_ID,
            GM_EXPERIENCE
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, ?, 'Ash', 0, 0, ?)",
            CHARACTER_ID,
            USER_ID,
            GUILD_ID,
            EXPERIENCE
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn request(amount: i64) -> UseGmExperienceRequest {
        UseGmExperienceRequest {
            guild_id: GUILD_ID,
            character_id: CHARACTER_ID,
            character_user_id: USER_ID,
            character_name: "Ash".into(),
            amount,
        }
    }

    /// Returns the GM experience of the user and the experience of the character.
    async fn balances(db: &Pool<Sqlite>) -> Result<(i64, i64), sqlx::Error> {
        let gm_experience = sqlx::query!(
            "SELECT gm_experience FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
            USER_ID,
            GUILD_ID
        )
        .fetch_one(db)
        .await?
        .gm_experience;
        let experience = sqlx::query!(
            "SELECT experience FROM character WHERE id = ?",
            CHARACTER_ID
        )
        .fetch_one(db)
        .await?
        .experience;
        Ok((gm_experience, experience))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn moves_gm_experience_to_the_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = use_gm_experience(&db, USER_ID, request(4)).await?;

        assert_eq!(
            UsedGmExperience {
                character_name: "Ash".into(),
                amount: 4,
                old_experience: EXPERIENCE,
                new_experience: EXPERIENCE + 4,
            },
            result
        );
        assert_eq!((6, EXPERIENCE + 4), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_use_more_than_owned(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = use_gm_experience(&db, USER_ID, request(GM_EXPERIENCE + 1)).await;

        assert!(matches!(
            result,
            Err(UseGmExperienceError::NotEnoughGmExperience {
                requested: 11,
                available: GM_EXPERIENCE,
            })
        ));
        assert_eq!((GM_EXPERIENCE, EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_calls_cannot_spend_the_same_experience(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            use_gm_experience(&db, USER_ID, request(GM_EXPERIENCE)),
            use_gm_experience(&db, USER_ID, request(GM_EXPERIENCE)),
        );

        let (succeeded, failed): (Vec<_>, Vec<_>) =
            [first, second].into_iter().partition(Result::is_ok);
        assert_eq!(1, succeeded.len());
        assert!(matches!(
            failed.as_slice(),
            [Err(UseGmExperienceError::NotEnoughGmExperience {
                available: 0,
                ..
            })]
        ));
        assert_eq!((0, EXPERIENCE + GM_EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_use_it_on_someone_elses_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = use_gm_experience(&db, OTHER_USER_ID, request(1)).await;

        assert!(matches!(
            result,
            Err(UseGmExperienceError::NotYourCharacter { .. })
        ));
        assert_eq!((GM_EXPERIENCE, EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_keeps_gm_experience(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let mut request = request(4);
        request.character_id += 1;

        let result = use_gm_experience(&db, USER_ID, request).await;

        assert!(matches!(
            result,
            Err(UseGmExperienceError::CharacterNotFound { .. })
        ));
        assert_eq!((GM_EXPERIENCE, EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn stores_gm_experience(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = store_gm_experience(&db, GUILD_ID, USER_ID, 4).await?;

        assert_eq!(StoredGmExperience { amount: 4 }, result);
        assert_eq!((GM_EXPERIENCE + 4, EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_stores_are_all_added(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            store_gm_experience(&db, GUILD_ID, USER_ID, 4),
            store_gm_experience(&db, GUILD_ID, USER_ID, 3),
        );
        first?;
        second?;

        assert_eq!((GM_EXPERIENCE + 7, EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_store_does_not_undo_a_use(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (stored, used) = tokio::join!(
            store_gm_experience(&db, GUILD_ID, USER_ID, 4),
            use_gm_experience(&db, USER_ID, request(GM_EXPERIENCE)),
        );
        stored?;
        used?;

        assert_eq!((4, EXPERIENCE + GM_EXPERIENCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn storing_for_an_unknown_user_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = store_gm_experience(&db, GUILD_ID, OTHER_USER_ID, 4).await;

        assert!(matches!(
            result,
            Err(StoreGmExperienceError::UserNotFound { .. })
        ));
        assert_eq!((GM_EXPERIENCE, EXPERIENCE), balances(&db).await?);
        Ok(())
    }
}
