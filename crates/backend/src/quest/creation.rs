//! Creating the quest of a channel.

use super::SelectionMechanism;
use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct NewQuest {
    pub guild_id: i64,
    /// The channel of the quest, which also identifies it.
    pub quest_id: i64,
    pub creator_id: i64,
    pub bot_message_id: i64,
    pub description_message_id: i64,
    pub maximum_participants: i64,
    pub mechanism: SelectionMechanism,
}

#[derive(Debug)]
pub enum CreationError {
    AlreadyExists,
    Database(sqlx::Error),
}

impl fmt::Display for CreationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreationError::AlreadyExists => write!(f, "the channel already has a quest"),
            CreationError::Database(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CreationError {}

pub async fn create_quest(
    database: &Pool<Sqlite>,
    quest: &NewQuest,
    now: i64,
) -> Result<(), CreationError> {
    let mechanism = quest.mechanism as i64;
    sqlx::query!(
        "INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, maximum_participant_count, participant_selection_mechanism, quest_description_message_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        quest.guild_id,
        quest.quest_id,
        quest.creator_id,
        quest.bot_message_id,
        now,
        quest.maximum_participants,
        mechanism,
        quest.description_message_id
    )
    .execute(database)
    .await
    .map_err(|e| match e.as_database_error() {
        Some(error) if error.is_unique_violation() => CreationError::AlreadyExists,
        _ => CreationError::Database(e),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::settings;
    use crate::quest::test_data::{self, GUILD_ID, OWNER_ID, QUEST_ID};

    fn new_quest(quest_id: i64) -> NewQuest {
        NewQuest {
            guild_id: GUILD_ID,
            quest_id,
            creator_id: OWNER_ID,
            bot_message_id: 400,
            description_message_id: 700,
            maximum_participants: 4,
            mechanism: SelectionMechanism::GMPicks,
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn creates_a_quest_once_per_channel(db: Pool<Sqlite>) {
        // Provides the guild and the user.
        test_data::quest(&db, 5, &[]).await;
        let quest_id = QUEST_ID + 1;

        create_quest(&db, &new_quest(quest_id), 1000).await.unwrap();
        let second = create_quest(&db, &new_quest(quest_id), 2000).await;

        assert!(matches!(second, Err(CreationError::AlreadyExists)));
        let stored = settings(&db, quest_id).await.unwrap();
        assert_eq!(400, stored.bot_message_id);
        assert_eq!(4, stored.maximum_participants);
        assert_eq!(SelectionMechanism::GMPicks, stored.mechanism);
    }
}
