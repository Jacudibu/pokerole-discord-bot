//! Marking a quest as completed for characters.

use super::{QuestError, ensure_exists};
use sqlx::{Pool, Sqlite};

/// Writes everything or nothing. Completing a quest again, for example to add a
/// forgotten character, keeps the original completion time.
pub async fn complete_quest(
    database: &Pool<Sqlite>,
    quest_id: i64,
    character_ids: &[i64],
    now: i64,
) -> Result<(), QuestError> {
    let mut transaction = database.begin().await?;

    // Writing first, so concurrent changes wait for each other instead of failing.
    sqlx::query!(
        "UPDATE quest SET completion_timestamp = COALESCE(completion_timestamp, ?) WHERE channel_id = ?",
        now,
        quest_id
    )
    .execute(&mut *transaction)
    .await?;
    ensure_exists(&mut transaction, quest_id).await?;

    for character_id in character_ids {
        sqlx::query!(
            "INSERT INTO quest_completion (quest_id, character_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            quest_id,
            character_id,
        )
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::test_data::{self, QUEST_ID};

    async fn completion_timestamp(db: &Pool<Sqlite>) -> Option<i64> {
        sqlx::query!(
            "SELECT completion_timestamp FROM quest WHERE channel_id = ?",
            QUEST_ID
        )
        .fetch_one(db)
        .await
        .unwrap()
        .completion_timestamp
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn completing_again_keeps_first_timestamp(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1]).await;

        complete_quest(&db, QUEST_ID, &[1], 1000).await.unwrap();
        complete_quest(&db, QUEST_ID, &[1], 2000).await.unwrap();

        assert_eq!(Some(1000), completion_timestamp(&db).await);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn failure_writes_nothing(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1]).await;

        // Character 999 does not exist, which violates the foreign key.
        let result = complete_quest(&db, QUEST_ID, &[1, 999], 1000).await;

        assert!(result.is_err());
        assert_eq!(None, completion_timestamp(&db).await);
        let completions = sqlx::query!("SELECT character_id FROM quest_completion")
            .fetch_all(&db)
            .await
            .unwrap();
        assert!(completions.is_empty());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_quest_is_rejected(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1]).await;

        let result = complete_quest(&db, QUEST_ID + 1, &[1], 1000).await;

        assert!(matches!(result, Err(QuestError::NotFound)));
    }
}
