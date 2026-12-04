//! Players signing their characters up for a quest, and out again.

use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct AvailableCharacter {
    pub id: i64,
    pub name: String,
}

#[derive(Debug)]
pub enum SignUpError {
    AlreadySignedUp,
    Database(sqlx::Error),
}

impl fmt::Display for SignUpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignUpError::AlreadySignedUp => write!(f, "character is already signed up"),
            SignUpError::Database(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SignUpError {}

/// The characters this user may sign up.
pub async fn available_characters(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
) -> Result<Vec<AvailableCharacter>, sqlx::Error> {
    sqlx::query_as!(
        AvailableCharacter,
        "SELECT id, name FROM character WHERE user_id = ? AND guild_id = ? AND is_retired = false",
        user_id,
        guild_id
    )
    .fetch_all(database)
    .await
}

pub async fn sign_up(
    database: &Pool<Sqlite>,
    quest_id: i64,
    character_id: i64,
    timestamp: i64,
) -> Result<(), SignUpError> {
    sqlx::query!(
        "INSERT INTO quest_signup (quest_id, character_id, timestamp) VALUES (?, ?, ?)",
        quest_id,
        character_id,
        timestamp
    )
    .execute(database)
    .await
    .map_err(|e| match e.as_database_error() {
        Some(error) if error.is_unique_violation() => SignUpError::AlreadySignedUp,
        _ => SignUpError::Database(e),
    })?;
    Ok(())
}

/// Removes all characters of this user from the quest. Returns how many were signed up.
pub async fn sign_out(
    database: &Pool<Sqlite>,
    quest_id: i64,
    guild_id: i64,
    user_id: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        "DELETE FROM quest_signup WHERE quest_id = ? AND character_id IN (SELECT id as character_id FROM character WHERE user_id = ? AND guild_id = ?)",
        quest_id,
        user_id,
        guild_id
    )
    .execute(database)
    .await?;

    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::test_data::{self, GUILD_ID, OWNER_ID, PLAYER_ID, QUEST_ID};

    async fn signup_count(db: &Pool<Sqlite>) -> usize {
        sqlx::query!("SELECT character_id FROM quest_signup")
            .fetch_all(db)
            .await
            .unwrap()
            .len()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn signing_up_twice_is_rejected(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1]).await;

        sign_up(&db, QUEST_ID, 1, 10).await.unwrap();
        let second = sign_up(&db, QUEST_ID, 1, 20).await;

        assert!(matches!(second, Err(SignUpError::AlreadySignedUp)));
        assert_eq!(1, signup_count(&db).await);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sign_out_only_removes_own_characters(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1, 2]).await;
        sign_up(&db, QUEST_ID, 1, 10).await.unwrap();
        sign_up(&db, QUEST_ID, 2, 10).await.unwrap();

        let by_other = sign_out(&db, QUEST_ID, GUILD_ID, OWNER_ID).await.unwrap();
        assert_eq!(0, by_other);
        assert_eq!(2, signup_count(&db).await);

        let by_player = sign_out(&db, QUEST_ID, GUILD_ID, PLAYER_ID).await.unwrap();
        assert_eq!(2, by_player);
        assert_eq!(0, signup_count(&db).await);
    }
}
