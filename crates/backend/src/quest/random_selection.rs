//! The quest owner filling the free spots with random signups.

use rand::{Rng, RngExt};
use sqlx::{Pool, Sqlite};
use std::fmt;

#[derive(Debug, PartialEq)]
pub struct ChosenParticipant {
    pub character_id: i64,
    pub character_name: String,
    pub user_id: i64,
}

/// Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum SelectionError {
    NotQuestOwner,
    QuestFull,
    NobodyWaiting,
    Database(sqlx::Error),
}

impl fmt::Display for SelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SelectionError::NotQuestOwner => write!(f, "not the quest owner"),
            SelectionError::QuestFull => write!(f, "the quest is full"),
            SelectionError::NobodyWaiting => write!(f, "nobody is waiting"),
            SelectionError::Database(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SelectionError {}

impl From<sqlx::Error> for SelectionError {
    fn from(value: sqlx::Error) -> Self {
        SelectionError::Database(value)
    }
}

pub async fn select_random_participants(
    database: &Pool<Sqlite>,
    quest_id: i64,
    user_id: i64,
    rng: &mut (impl Rng + Send),
) -> Result<Vec<ChosenParticipant>, SelectionError> {
    let mut transaction = database.begin().await?;
    // Writing before reading makes concurrent selections wait for each other instead of both
    // filling the same free spots.
    sqlx::query!(
        "UPDATE quest SET maximum_participant_count = maximum_participant_count WHERE channel_id = ?",
        quest_id
    )
    .execute(&mut *transaction)
    .await?;

    let quest = sqlx::query!(
        "SELECT creator_id, maximum_participant_count FROM quest WHERE channel_id = ?",
        quest_id
    )
    .fetch_one(&mut *transaction)
    .await?;

    if quest.creator_id != user_id {
        return Err(SelectionError::NotQuestOwner);
    }

    let accepted = sqlx::query!(
        "SELECT COUNT(*) as count FROM quest_signup WHERE quest_id = ? AND accepted = true",
        quest_id
    )
    .fetch_one(&mut *transaction)
    .await?;
    let free_spots = quest.maximum_participant_count - accepted.count as i64;
    if free_spots <= 0 {
        return Err(SelectionError::QuestFull);
    }

    let mut waiting = sqlx::query_as!(
        ChosenParticipant,
        "SELECT character.id as character_id, character.name as character_name, character.user_id as user_id
FROM quest_signup
INNER JOIN character ON
    quest_signup.character_id = character.id
WHERE quest_signup.quest_id = ? AND quest_signup.accepted = false
ORDER BY quest_signup.timestamp DESC",
        quest_id
    )
    .fetch_all(&mut *transaction)
    .await?;
    if waiting.is_empty() {
        return Err(SelectionError::NobodyWaiting);
    }

    let mut chosen = Vec::new();
    while (chosen.len() as i64) < free_spots && !waiting.is_empty() {
        let index = rng.random_range(0..waiting.len());
        chosen.push(waiting.remove(index));
    }

    for participant in &chosen {
        sqlx::query!(
            "UPDATE quest_signup SET accepted = true WHERE quest_id = ? AND character_id = ?",
            quest_id,
            participant.character_id
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;

    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::signup::sign_up;
    use crate::quest::test_data::{self, OWNER_ID, PLAYER_ID, QUEST_ID};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    async fn setup(db: &Pool<Sqlite>, maximum_participants: i64, character_ids: &[i64]) {
        test_data::quest(db, maximum_participants, character_ids).await;
        for &id in character_ids {
            sign_up(db, QUEST_ID, id, 10).await.unwrap();
        }
    }

    async fn select(
        db: &Pool<Sqlite>,
        user_id: i64,
    ) -> Result<Vec<ChosenParticipant>, SelectionError> {
        let mut rng = StdRng::seed_from_u64(0);
        select_random_participants(db, QUEST_ID, user_id, &mut rng).await
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_the_owner_may_select(db: Pool<Sqlite>) {
        setup(&db, 2, &[1]).await;

        let result = select(&db, PLAYER_ID).await;

        assert!(matches!(result, Err(SelectionError::NotQuestOwner)));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fills_only_the_free_spots(db: Pool<Sqlite>) {
        setup(&db, 2, &[1, 2, 3]).await;

        assert_eq!(2, select(&db, OWNER_ID).await.unwrap().len());
        let again = select(&db, OWNER_ID).await;

        assert!(matches!(again, Err(SelectionError::QuestFull)));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reports_when_nobody_is_waiting(db: Pool<Sqlite>) {
        setup(&db, 2, &[]).await;

        let result = select(&db, OWNER_ID).await;

        assert!(matches!(result, Err(SelectionError::NobodyWaiting)));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_selections_do_not_overfill(db: Pool<Sqlite>) {
        setup(&db, 1, &[1, 2]).await;

        let (first, second) = tokio::join!(select(&db, OWNER_ID), select(&db, OWNER_ID));

        assert_ne!(first.is_ok(), second.is_ok());
    }
}
