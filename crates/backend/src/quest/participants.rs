//! The signups of a quest, and the owner or an admin changing them by hand.

use super::{QuestError, ensure_exists};
use sqlx::{Pool, Sqlite};

pub struct Signup {
    pub character_id: i64,
    pub character_name: String,
    pub character_experience: i64,
    pub stat_channel_id: i64,
    pub user_id: i64,
    pub accepted: bool,
}

/// Accepted signups come first, each group ordered by signup time.
pub async fn signups(database: &Pool<Sqlite>, quest_id: i64) -> Result<Vec<Signup>, sqlx::Error> {
    sqlx::query_as!(
        Signup,
        r#"SELECT character.id as character_id, character.name as character_name,
       character.experience as character_experience, character.stat_channel_id as stat_channel_id,
       character.user_id as user_id, quest_signup.accepted as "accepted: bool"
FROM quest_signup
INNER JOIN character ON
    quest_signup.character_id = character.id
WHERE quest_id = ?
ORDER BY quest_signup.accepted DESC, quest_signup.timestamp"#,
        quest_id
    )
    .fetch_all(database)
    .await
}

/// Accepts the characters, skipping the waiting queue. All of them or none.
pub async fn add_participants(
    database: &Pool<Sqlite>,
    quest_id: i64,
    character_ids: &[i64],
    now: i64,
) -> Result<(), QuestError> {
    let mut transaction = database.begin().await?;
    // A no-op write first, so concurrent changes wait for each other instead of failing.
    // Without the quest, the inserts would only fail with a foreign key error.
    sqlx::query!(
        "UPDATE quest SET maximum_participant_count = maximum_participant_count WHERE channel_id = ?",
        quest_id
    )
    .execute(&mut *transaction)
    .await?;
    ensure_exists(&mut transaction, quest_id).await?;

    for character_id in character_ids {
        sqlx::query!(
            "INSERT INTO quest_signup (quest_id, character_id, timestamp, accepted) VALUES (?, ?, ?, true)
ON CONFLICT (quest_id, character_id) DO UPDATE SET accepted = true",
            quest_id,
            character_id,
            now,
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn remove_participants(
    database: &Pool<Sqlite>,
    quest_id: i64,
    character_ids: &[i64],
) -> Result<(), QuestError> {
    let mut transaction = database.begin().await?;
    for character_id in character_ids {
        sqlx::query!(
            "DELETE FROM quest_signup WHERE quest_id = ? AND character_id = ?",
            quest_id,
            character_id,
        )
        .execute(&mut *transaction)
        .await?;
    }
    ensure_exists(&mut transaction, quest_id).await?;
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::signup::sign_up;
    use crate::quest::test_data::{self, QUEST_ID};

    async fn accepted(db: &Pool<Sqlite>) -> Vec<(i64, bool)> {
        signups(db, QUEST_ID)
            .await
            .unwrap()
            .into_iter()
            .map(|x| (x.character_id, x.accepted))
            .collect()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn adding_accepts_new_and_waiting_characters(db: Pool<Sqlite>) {
        test_data::quest(&db, 1, &[1, 2]).await;
        sign_up(&db, QUEST_ID, 1, 10).await.unwrap();

        add_participants(&db, QUEST_ID, &[1, 2], 20).await.unwrap();

        assert_eq!(vec![(1, true), (2, true)], accepted(&db).await);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn removes_only_the_given_characters(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1, 2]).await;
        add_participants(&db, QUEST_ID, &[1, 2], 20).await.unwrap();

        remove_participants(&db, QUEST_ID, &[1]).await.unwrap();

        assert_eq!(vec![(2, true)], accepted(&db).await);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_quest_is_rejected(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1]).await;

        let added = add_participants(&db, QUEST_ID + 1, &[1], 20).await;
        let removed = remove_participants(&db, QUEST_ID + 1, &[1]).await;

        assert!(matches!(added, Err(QuestError::NotFound)));
        assert!(matches!(removed, Err(QuestError::NotFound)));
    }
}
