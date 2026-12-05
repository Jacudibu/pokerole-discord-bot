//! The character post, the message in a server which shows a character's sheet.

use sqlx::{Pool, Sqlite};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn finds_the_channel_of_a_character_post(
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

        assert_eq!(42, post_channel_id(&db, 3).await?);
        assert!(post_channel_id(&db, 999).await.is_err());
        Ok(())
    }
}
