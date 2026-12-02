use crate::character::CharacterRef;
use sqlx::{Pool, Sqlite, SqliteConnection};
use std::fmt;

#[derive(Debug, PartialEq)]
pub struct ExperienceReward {
    pub character_id: i64,
    pub character_name: String,
    pub old_experience: i64,
    pub new_experience: i64,
}

/// Describes why experience was not rewarded. Nothing has been changed in any of these cases,
/// except possibly for [RewardError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum RewardError {
    GuildNotFound { guild_id: i64 },
    CharacterNotFound { character_name: String },
    Database(sqlx::Error),
}

impl fmt::Display for RewardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RewardError::GuildNotFound { guild_id } => write!(f, "guild {guild_id} not found"),
            RewardError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            RewardError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for RewardError {}

impl From<sqlx::Error> for RewardError {
    fn from(value: sqlx::Error) -> Self {
        RewardError::Database(value)
    }
}

/// Adds experience to all of the characters. The amount can be negative.
/// Either all of it happens or nothing does.
pub async fn reward_experience(
    database: &Pool<Sqlite>,
    characters: Vec<CharacterRef>,
    amount: i64,
) -> Result<Vec<ExperienceReward>, RewardError> {
    let mut transaction = database.begin().await?;
    let mut rewards = Vec::with_capacity(characters.len());
    for character in characters {
        rewards.push(add_experience(&mut transaction, character, amount).await?);
    }
    transaction.commit().await?;

    Ok(rewards)
}

/// Adds experience to a single character, as part of the transaction of the caller.
pub(crate) async fn add_experience(
    connection: &mut SqliteConnection,
    character: CharacterRef,
    amount: i64,
) -> Result<ExperienceReward, RewardError> {
    // Adding in the statement itself keeps concurrent rewards from overwriting each other.
    let updated = sqlx::query!(
        "UPDATE character SET experience = experience + ? WHERE id = ?",
        amount,
        character.id
    )
    .execute(&mut *connection)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(RewardError::CharacterNotFound {
            character_name: character.name,
        });
    }

    let record = sqlx::query!(
        "SELECT experience FROM character WHERE id = ?",
        character.id
    )
    .fetch_one(&mut *connection)
    .await?;

    Ok(ExperienceReward {
        character_id: character.id,
        character_name: character.name,
        old_experience: record.experience - amount,
        new_experience: record.experience,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const ASH_ID: i64 = 400;
    const GARY_ID: i64 = 401;
    const EXPERIENCE: i64 = 50;

    // These fixtures don't depend on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        for (id, name) in [(ASH_ID, "Ash"), (GARY_ID, "Gary")] {
            sqlx::query!(
                "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, 500, ?, ?, 0, 0, ?)",
                id,
                GUILD_ID,
                name,
                EXPERIENCE
            )
            .execute(db)
            .await?;
        }
        Ok(())
    }

    fn character(id: i64, name: &str) -> CharacterRef {
        CharacterRef {
            id,
            name: name.into(),
        }
    }

    async fn experience(db: &Pool<Sqlite>, character_id: i64) -> Result<i64, sqlx::Error> {
        let record = sqlx::query!(
            "SELECT experience FROM character WHERE id = ?",
            character_id
        )
        .fetch_one(db)
        .await?;
        Ok(record.experience)
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn rewards_every_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let characters = vec![character(ASH_ID, "Ash"), character(GARY_ID, "Gary")];

        let rewards = reward_experience(&db, characters, 7).await?;

        assert_eq!(
            vec![
                ExperienceReward {
                    character_id: ASH_ID,
                    character_name: "Ash".into(),
                    old_experience: EXPERIENCE,
                    new_experience: EXPERIENCE + 7,
                },
                ExperienceReward {
                    character_id: GARY_ID,
                    character_name: "Gary".into(),
                    old_experience: EXPERIENCE,
                    new_experience: EXPERIENCE + 7,
                },
            ],
            rewards
        );
        assert_eq!(EXPERIENCE + 7, experience(&db, ASH_ID).await?);
        assert_eq!(EXPERIENCE + 7, experience(&db, GARY_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn negative_amounts_remove_experience(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let rewards = reward_experience(&db, vec![character(ASH_ID, "Ash")], -20).await?;

        assert_eq!(EXPERIENCE, rewards[0].old_experience);
        assert_eq!(EXPERIENCE - 20, rewards[0].new_experience);
        assert_eq!(EXPERIENCE - 20, experience(&db, ASH_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_rewards_are_all_applied(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            reward_experience(&db, vec![character(ASH_ID, "Ash")], 3),
            reward_experience(&db, vec![character(ASH_ID, "Ash")], 4),
        );
        first?;
        second?;

        assert_eq!(EXPERIENCE + 7, experience(&db, ASH_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let characters = vec![character(ASH_ID, "Ash"), character(999, "Nobody")];

        let result = reward_experience(&db, characters, 7).await;

        assert!(matches!(
            result,
            Err(RewardError::CharacterNotFound { character_name }) if character_name == "Nobody"
        ));
        assert_eq!(EXPERIENCE, experience(&db, ASH_ID).await?);
        Ok(())
    }
}
