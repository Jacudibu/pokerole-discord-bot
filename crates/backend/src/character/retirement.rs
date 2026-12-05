//! Retiring characters, and bringing them back.

use crate::character::CharacterRef;
use sqlx::{Pool, Sqlite};

/// All characters of a user in a server, including retired ones.
pub async fn characters_of_user(
    database: &Pool<Sqlite>,
    user_id: i64,
    guild_id: i64,
) -> Result<Vec<CharacterRef>, sqlx::Error> {
    sqlx::query_as!(
        CharacterRef,
        "SELECT id, name FROM character WHERE user_id = ? AND guild_id = ? ORDER BY id",
        user_id,
        guild_id
    )
    .fetch_all(database)
    .await
}

/// Marks a character as retired and returns the channel of its character post.
pub async fn retire_character(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!(
        "UPDATE character SET is_retired = true WHERE id = ? RETURNING stat_channel_id",
        character_id
    )
    .fetch_one(database)
    .await?;
    Ok(record.stat_channel_id)
}

pub async fn unretire_character(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE character SET is_retired = false WHERE id = ?",
        character_id
    )
    .execute(database)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn retires_a_character_of_the_user(
        db: Pool<Sqlite>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(&db)
            .await?;
        sqlx::query!("INSERT INTO guild (id) VALUES (2)")
            .execute(&db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (1, 2)")
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id) \
             VALUES (3, 1, 2, 'Ash', 0, 42, 0, 25)"
        )
        .execute(&db)
        .await?;

        let characters = characters_of_user(&db, 1, 2).await?;
        assert_eq!(
            vec![CharacterRef {
                id: 3,
                name: "Ash".to_string()
            }],
            characters
        );

        assert_eq!(42, retire_character(&db, 3).await?);
        let record = sqlx::query!("SELECT is_retired FROM character WHERE id = 3")
            .fetch_one(&db)
            .await?;
        assert!(record.is_retired);
        assert!(retire_character(&db, 999).await.is_err());

        unretire_character(&db, 3).await?;
        let record = sqlx::query!("SELECT is_retired FROM character WHERE id = 3")
            .fetch_one(&db)
            .await?;
        assert!(!record.is_retired);
        Ok(())
    }
}
