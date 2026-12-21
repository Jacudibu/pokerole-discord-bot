//! The character post, the message in a server which shows a character's sheet.

use sqlx::{Pool, Sqlite};
use std::fmt;

/// The channel which holds the character post.
pub async fn post_channel_id(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT stat_channel_id FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    Ok(record.stat_channel_id)
}

/// Where a character lives and who owns them, which decides the dataset their post is built with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostOwner {
    pub guild_id: i64,
    pub user_id: i64,
}

pub async fn post_owner(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<PostOwner, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT guild_id, user_id FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    Ok(PostOwner {
        guild_id: record.guild_id,
        user_id: record.user_id,
    })
}

/// Remembers where the character post of a character is.
pub async fn set_post_location(
    database: &Pool<Sqlite>,
    character_id: i64,
    channel_id: i64,
    message_id: i64,
) -> Result<(), SetPostError> {
    let result = sqlx::query!(
        "UPDATE character SET stat_message_id = ?, stat_channel_id = ? WHERE id = ?",
        message_id,
        channel_id,
        character_id
    )
    .execute(database)
    .await?;

    if result.rows_affected() != 1 {
        return Err(SetPostError::UnknownCharacter);
    }
    Ok(())
}

#[derive(Debug)]
pub enum SetPostError {
    UnknownCharacter,
    Database(sqlx::Error),
}

impl fmt::Display for SetPostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetPostError::UnknownCharacter => write!(f, "unknown character"),
            SetPostError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for SetPostError {}

impl From<sqlx::Error> for SetPostError {
    fn from(value: sqlx::Error) -> Self {
        SetPostError::Database(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Character 3, whose post is in channel 42.
    async fn insert_character(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO guild (id) VALUES (2)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (1, 2)")
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id) \
             VALUES (3, 1, 2, 'Ash', 0, 42, 0, 25)"
        )
        .execute(db)
        .await?;

        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn finds_the_channel_of_a_character_post(db: Pool<Sqlite>) -> TestResult {
        insert_character(&db).await?;

        assert_eq!(42, post_channel_id(&db, 3).await?);
        assert!(post_channel_id(&db, 999).await.is_err());
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn moves_a_character_post(db: Pool<Sqlite>) -> TestResult {
        insert_character(&db).await?;

        set_post_location(&db, 3, 50, 60).await?;

        assert_eq!(50, post_channel_id(&db, 3).await?);
        let unknown = set_post_location(&db, 999, 50, 60).await;
        assert!(matches!(unknown, Err(SetPostError::UnknownCharacter)));
        Ok(())
    }
}
