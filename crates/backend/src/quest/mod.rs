pub mod completion;
pub mod creation;
pub mod history;
pub mod participants;
pub mod random_selection;
pub mod signup;

use sqlx::{Pool, Sqlite, SqliteConnection};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionMechanism {
    FirstComeFirstServe = 1,
    GMPicks = 2,
    Random = 3,
}

impl SelectionMechanism {
    fn from_database(value: i64) -> Option<Self> {
        [Self::FirstComeFirstServe, Self::GMPicks, Self::Random]
            .into_iter()
            .find(|x| *x as i64 == value)
    }
}

/// Why a change to a quest was not made. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum QuestError {
    NotFound,
    Database(sqlx::Error),
}

impl std::fmt::Display for QuestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuestError::NotFound => write!(f, "quest not found"),
            QuestError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for QuestError {}

impl From<sqlx::Error> for QuestError {
    fn from(value: sqlx::Error) -> Self {
        QuestError::Database(value)
    }
}

async fn ensure_exists(connection: &mut SqliteConnection, quest_id: i64) -> Result<(), QuestError> {
    sqlx::query!(
        "SELECT channel_id FROM quest WHERE channel_id = ?",
        quest_id
    )
    .fetch_optional(connection)
    .await?
    .map(|_| ())
    .ok_or(QuestError::NotFound)
}

pub struct QuestSettings {
    pub bot_message_id: i64,
    pub maximum_participants: i64,
    pub mechanism: SelectionMechanism,
}

pub async fn settings(
    database: &Pool<Sqlite>,
    quest_id: i64,
) -> Result<QuestSettings, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT bot_message_id, maximum_participant_count, participant_selection_mechanism FROM quest WHERE channel_id = ?",
        quest_id
    )
    .fetch_one(database)
    .await?;

    let mechanism = SelectionMechanism::from_database(record.participant_selection_mechanism)
        .ok_or_else(|| sqlx::Error::Decode("unknown participant selection mechanism".into()))?;

    Ok(QuestSettings {
        bot_message_id: record.bot_message_id,
        maximum_participants: record.maximum_participant_count,
        mechanism,
    })
}

#[cfg(test)]
mod test_data;
