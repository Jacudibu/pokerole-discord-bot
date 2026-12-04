use sqlx::{Pool, Sqlite, SqliteConnection};
use std::fmt;

pub struct SparParticipant {
    pub character_id: i64,
    pub character_name: String,
}

#[derive(Debug, PartialEq)]
pub struct ExperienceChange {
    pub old_experience: i64,
    pub new_experience: i64,
}

#[derive(Debug, PartialEq)]
pub struct TrackedParticipant {
    pub character_id: i64,
    pub character_name: String,
    /// `None` if the character already reached the weekly limit.
    pub reward: Option<ExperienceChange>,
}

#[derive(Debug, PartialEq)]
pub struct SparringSession {
    /// What each rewarded participant received.
    pub experience_value: i64,
    pub participants: Vec<TrackedParticipant>,
}

/// Describes why a sparring session was not tracked. Nothing has been changed in any of these
/// cases, except possibly for [SparError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum SparError {
    GuildNotFound { guild_id: i64 },
    CharacterNotFound { character_name: String },
    Database(sqlx::Error),
}

impl fmt::Display for SparError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SparError::GuildNotFound { guild_id } => write!(f, "guild {guild_id} not found"),
            SparError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            SparError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for SparError {}

impl From<sqlx::Error> for SparError {
    fn from(value: sqlx::Error) -> Self {
        SparError::Database(value)
    }
}

struct SparSettings {
    weekly_spar_limit: i64,
    weekly_spar_reward: i64,
}

/// Counts a sparring session for all participants and rewards those who have not reached the
/// weekly limit yet. Either all of it happens or nothing does.
pub async fn track_sparring(
    database: &Pool<Sqlite>,
    guild_id: i64,
    participants: Vec<SparParticipant>,
) -> Result<SparringSession, SparError> {
    let settings = sqlx::query_as!(
        SparSettings,
        "SELECT weekly_spar_limit, weekly_spar_reward FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await?
    .ok_or(SparError::GuildNotFound { guild_id })?;

    let mut transaction = database.begin().await?;
    let mut tracked = Vec::with_capacity(participants.len());
    for participant in participants {
        tracked.push(track_participant(&mut transaction, &settings, participant).await?);
    }
    transaction.commit().await?;

    Ok(SparringSession {
        experience_value: settings.weekly_spar_reward,
        participants: tracked,
    })
}

async fn track_participant(
    connection: &mut SqliteConnection,
    settings: &SparSettings,
    participant: SparParticipant,
) -> Result<TrackedParticipant, SparError> {
    // Counting before reading keeps concurrent sessions from seeing the same count.
    // As the first statement of the transaction, it also makes them wait instead of failing.
    let counted = sqlx::query!(
        "UPDATE character SET total_spar_count = total_spar_count + 1, \
         weekly_spar_count = weekly_spar_count + 1 WHERE id = ?",
        participant.character_id
    )
    .execute(&mut *connection)
    .await?;
    if counted.rows_affected() == 0 {
        return Err(SparError::CharacterNotFound {
            character_name: participant.character_name,
        });
    }

    let record = sqlx::query!(
        "SELECT weekly_spar_count, experience FROM character WHERE id = ?",
        participant.character_id
    )
    .fetch_one(&mut *connection)
    .await?;

    let reward = if record.weekly_spar_count <= settings.weekly_spar_limit {
        sqlx::query!(
            "UPDATE character SET experience = experience + ? WHERE id = ?",
            settings.weekly_spar_reward,
            participant.character_id
        )
        .execute(&mut *connection)
        .await?;
        Some(ExperienceChange {
            old_experience: record.experience,
            new_experience: record.experience + settings.weekly_spar_reward,
        })
    } else {
        None
    };

    Ok(TrackedParticipant {
        character_id: participant.character_id,
        character_name: participant.character_name,
        reward,
    })
}

/// Starts a new week: every character can be rewarded for sparring again.
pub async fn reset_weekly_spar_counts(database: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
    sqlx::query!("UPDATE character SET weekly_spar_count = 0")
        .execute(database)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const ASH_ID: i64 = 400;
    const GARY_ID: i64 = 401;
    const LIMIT: i64 = 3;
    const REWARD: i64 = 5;
    const EXPERIENCE: i64 = 50;

    // These fixtures don't depend on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO guild (id, weekly_spar_limit, weekly_spar_reward) VALUES (?, ?, ?)",
            GUILD_ID,
            LIMIT,
            REWARD
        )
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

    fn participant(character_id: i64, name: &str) -> SparParticipant {
        SparParticipant {
            character_id,
            character_name: name.into(),
        }
    }

    fn both() -> Vec<SparParticipant> {
        vec![participant(ASH_ID, "Ash"), participant(GARY_ID, "Gary")]
    }

    async fn set_weekly_count(db: &Pool<Sqlite>, character_id: i64, count: i64) -> TestResult {
        sqlx::query!(
            "UPDATE character SET weekly_spar_count = ?, total_spar_count = ? WHERE id = ?",
            count,
            count,
            character_id
        )
        .execute(db)
        .await?;
        Ok(())
    }

    /// Returns the total count, weekly count and experience.
    async fn state(db: &Pool<Sqlite>, character_id: i64) -> Result<(i64, i64, i64), sqlx::Error> {
        let record = sqlx::query!(
            "SELECT total_spar_count, weekly_spar_count, experience FROM character WHERE id = ?",
            character_id
        )
        .fetch_one(db)
        .await?;
        Ok((
            record.total_spar_count,
            record.weekly_spar_count,
            record.experience,
        ))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn counts_and_rewards_participants_below_the_limit(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        set_weekly_count(&db, GARY_ID, LIMIT).await?;

        let result = track_sparring(&db, GUILD_ID, both()).await?;

        assert_eq!(REWARD, result.experience_value);
        assert_eq!(
            Some(ExperienceChange {
                old_experience: EXPERIENCE,
                new_experience: EXPERIENCE + REWARD,
            }),
            result.participants[0].reward
        );
        assert_eq!(None, result.participants[1].reward);
        assert_eq!((1, 1, EXPERIENCE + REWARD), state(&db, ASH_ID).await?);
        assert_eq!(
            (LIMIT + 1, LIMIT + 1, EXPERIENCE),
            state(&db, GARY_ID).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_sessions_are_all_counted_and_respect_the_limit(
        db: Pool<Sqlite>,
    ) -> TestResult {
        create_fixture(&db).await?;
        set_weekly_count(&db, ASH_ID, LIMIT - 1).await?;

        let (first, second) = tokio::join!(
            track_sparring(&db, GUILD_ID, vec![participant(ASH_ID, "Ash")]),
            track_sparring(&db, GUILD_ID, vec![participant(ASH_ID, "Ash")]),
        );

        let rewards = [first?, second?]
            .iter()
            .filter(|x| x.participants[0].reward.is_some())
            .count();
        assert_eq!(1, rewards);
        assert_eq!(
            (LIMIT + 1, LIMIT + 1, EXPERIENCE + REWARD),
            state(&db, ASH_ID).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let participants = vec![participant(ASH_ID, "Ash"), participant(999, "Nobody")];

        let result = track_sparring(&db, GUILD_ID, participants).await;

        assert!(matches!(
            result,
            Err(SparError::CharacterNotFound { character_name }) if character_name == "Nobody"
        ));
        assert_eq!((0, 0, EXPERIENCE), state(&db, ASH_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_guild_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = track_sparring(&db, GUILD_ID + 1, both()).await;

        assert!(matches!(result, Err(SparError::GuildNotFound { .. })));
        assert_eq!((0, 0, EXPERIENCE), state(&db, ASH_ID).await?);
        Ok(())
    }
}
