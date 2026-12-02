use crate::character::CharacterRef;
use crate::character::experience::{self, ExperienceReward, RewardError};
use sqlx::{Pool, Sqlite};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NewPlayerHelp {
    CombatTutorial,
    Tour,
}

#[derive(Debug, PartialEq)]
pub struct TrackedHelp {
    pub reward: ExperienceReward,
}

/// Counts a combat tutorial or tour for the character, and rewards them with the experience
/// which is configured for it on the server. Either all of it happens or nothing does.
pub async fn track_new_player_help(
    database: &Pool<Sqlite>,
    guild_id: i64,
    character: CharacterRef,
    help: NewPlayerHelp,
) -> Result<TrackedHelp, RewardError> {
    let reward_amount = match help {
        NewPlayerHelp::CombatTutorial => sqlx::query!(
            "SELECT new_player_combat_tutorial_reward FROM guild WHERE id = ?",
            guild_id
        )
        .fetch_optional(database)
        .await?
        .map(|x| x.new_player_combat_tutorial_reward),
        NewPlayerHelp::Tour => sqlx::query!(
            "SELECT new_player_tour_reward FROM guild WHERE id = ?",
            guild_id
        )
        .fetch_optional(database)
        .await?
        .map(|x| x.new_player_tour_reward),
    }
    .ok_or(RewardError::GuildNotFound { guild_id })?;

    let mut transaction = database.begin().await?;

    // Counting first makes concurrent calls wait for each other instead of failing.
    let counted = match help {
        NewPlayerHelp::CombatTutorial => {
            sqlx::query!(
                "UPDATE character SET total_new_player_combat_tutorial_count = total_new_player_combat_tutorial_count + 1 WHERE id = ?",
                character.id
            )
            .execute(&mut *transaction)
            .await?
        }
        NewPlayerHelp::Tour => {
            sqlx::query!(
                "UPDATE character SET total_new_player_tour_count = total_new_player_tour_count + 1 WHERE id = ?",
                character.id
            )
            .execute(&mut *transaction)
            .await?
        }
    };
    if counted.rows_affected() == 0 {
        return Err(RewardError::CharacterNotFound {
            character_name: character.name,
        });
    }

    let reward = experience::add_experience(&mut transaction, character, reward_amount).await?;
    transaction.commit().await?;

    Ok(TrackedHelp { reward })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const ASH_ID: i64 = 400;
    const EXPERIENCE: i64 = 50;
    const TUTORIAL_REWARD: i64 = 6;
    const TOUR_REWARD: i64 = 9;

    // These fixtures don't depend on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO guild (id, new_player_combat_tutorial_reward, new_player_tour_reward) VALUES (?, ?, ?)",
            GUILD_ID,
            TUTORIAL_REWARD,
            TOUR_REWARD
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, 500, ?, 'Ash', 0, 0, ?)",
            ASH_ID,
            GUILD_ID,
            EXPERIENCE
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn ash() -> CharacterRef {
        CharacterRef {
            id: ASH_ID,
            name: "Ash".into(),
        }
    }

    /// Returns the tutorial count, tour count and experience.
    async fn state(db: &Pool<Sqlite>) -> Result<(i64, i64, i64), sqlx::Error> {
        let record = sqlx::query!(
            "SELECT total_new_player_combat_tutorial_count, total_new_player_tour_count, experience FROM character WHERE id = ?",
            ASH_ID
        )
        .fetch_one(db)
        .await?;
        Ok((
            record.total_new_player_combat_tutorial_count,
            record.total_new_player_tour_count,
            record.experience,
        ))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn combat_tutorial_is_counted_and_rewarded(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result =
            track_new_player_help(&db, GUILD_ID, ash(), NewPlayerHelp::CombatTutorial).await?;

        assert_eq!(
            TrackedHelp {
                reward: ExperienceReward {
                    character_id: ASH_ID,
                    character_name: "Ash".into(),
                    old_experience: EXPERIENCE,
                    new_experience: EXPERIENCE + TUTORIAL_REWARD,
                }
            },
            result
        );
        assert_eq!((1, 0, EXPERIENCE + TUTORIAL_REWARD), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tour_is_counted_and_rewarded(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = track_new_player_help(&db, GUILD_ID, ash(), NewPlayerHelp::Tour).await?;

        assert_eq!(EXPERIENCE + TOUR_REWARD, result.reward.new_experience);
        assert_eq!((0, 1, EXPERIENCE + TOUR_REWARD), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_tours_are_all_counted(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            track_new_player_help(&db, GUILD_ID, ash(), NewPlayerHelp::Tour),
            track_new_player_help(&db, GUILD_ID, ash(), NewPlayerHelp::Tour),
        );
        first?;
        second?;

        assert_eq!((0, 2, EXPERIENCE + 2 * TOUR_REWARD), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let nobody = CharacterRef {
            id: 999,
            name: "Nobody".into(),
        };

        let result = track_new_player_help(&db, GUILD_ID, nobody, NewPlayerHelp::Tour).await;

        assert!(matches!(
            result,
            Err(RewardError::CharacterNotFound { character_name }) if character_name == "Nobody"
        ));
        assert_eq!((0, 0, EXPERIENCE), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_guild_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = track_new_player_help(&db, GUILD_ID + 1, ash(), NewPlayerHelp::Tour).await;

        assert!(matches!(result, Err(RewardError::GuildNotFound { .. })));
        assert_eq!((0, 0, EXPERIENCE), state(&db).await?);
        Ok(())
    }
}
