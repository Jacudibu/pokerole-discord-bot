//! Overview over a player's active characters and GM activity on one server.

use crate::character::level::{calculate_current_experience, calculate_level_from_experience};
use crate::character::slots::load_character_slots;
use sqlx::{Pool, Sqlite};

#[derive(Debug, PartialEq)]
pub struct PlayerInfo {
    pub characters: Vec<PlayerCharacter>,
    pub total_level: i64,
    pub total_experience: i64,
    pub character_slots: i64,
    /// `None` if it couldn't be queried.
    pub hosted_quest_count: Option<i64>,
    /// `None` if it couldn't be queried, for example because the user is unknown on this server.
    pub gm_experience: Option<i64>,
}

#[derive(Debug, PartialEq)]
pub struct PlayerCharacter {
    pub name: String,
    pub species_id: i64,
    pub level: i64,
    /// The experience gained within the current level.
    pub experience: i64,
    pub stat_channel_id: i64,
}

/// Loads the info of a user. Retired characters are ignored.
/// Only failing to query the characters or their slots is an error.
pub async fn load_player_info(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
) -> Result<PlayerInfo, sqlx::Error> {
    let records = sqlx::query!(
        "SELECT name, species_api_id, experience, stat_channel_id FROM character \
         WHERE user_id = ? AND guild_id = ? AND is_retired = false",
        user_id,
        guild_id
    )
    .fetch_all(database)
    .await?;

    let mut total_level = 0;
    let mut total_experience = 0;
    let characters = records
        .into_iter()
        .map(|record| {
            let level = calculate_level_from_experience(record.experience);
            total_level += level;
            total_experience += record.experience;

            PlayerCharacter {
                name: record.name,
                species_id: record.species_api_id,
                level,
                experience: calculate_current_experience(record.experience),
                stat_channel_id: record.stat_channel_id,
            }
        })
        .collect();

    Ok(PlayerInfo {
        characters,
        total_level,
        total_experience,
        character_slots: load_character_slots(database, guild_id, user_id, total_level).await?,
        hosted_quest_count: count_hosted_quests(database, guild_id, user_id).await.ok(),
        gm_experience: query_gm_experience(database, guild_id, user_id).await.ok(),
    })
}

/// Only completed quests count.
async fn count_hosted_quests(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT COUNT(*) as count FROM quest \
         WHERE creator_id = ? AND guild_id = ? AND completion_timestamp IS NOT NULL",
        user_id,
        guild_id
    )
    .fetch_one(database)
    .await?;
    Ok(record.count)
}

async fn query_gm_experience(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT gm_experience FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
        user_id,
        guild_id
    )
    .fetch_one(database)
    .await?;
    Ok(record.gm_experience)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const USER_ID: i64 = 500;

    async fn create_user(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO user_in_guild (user_id, guild_id, gm_experience) VALUES (?, ?, 7)",
            USER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    async fn create_character(
        db: &Pool<Sqlite>,
        name: &str,
        experience: i64,
        is_retired: bool,
    ) -> TestResult {
        sqlx::query!(
            "INSERT INTO character (user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id, is_retired) \
             VALUES (?, ?, ?, 0, 200, ?, 25, ?)",
            USER_ID,
            GUILD_ID,
            name,
            experience,
            is_retired
        )
        .execute(db)
        .await?;
        Ok(())
    }

    async fn create_quest(
        db: &Pool<Sqlite>,
        channel_id: i64,
        completion_timestamp: Option<i64>,
    ) -> TestResult {
        sqlx::query!(
            "INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, completion_timestamp, maximum_participant_count, participant_selection_mechanism) \
             VALUES (?, ?, ?, 0, 0, ?, 4, 0)",
            GUILD_ID,
            channel_id,
            USER_ID,
            completion_timestamp
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sums_up_active_characters_and_completed_quests(db: Pool<Sqlite>) -> TestResult {
        create_user(&db).await?;
        create_character(&db, "Ash", 450, false).await?;
        create_character(&db, "Gary", 900, true).await?;
        create_quest(&db, 1, Some(1)).await?;
        create_quest(&db, 2, None).await?;

        let result = load_player_info(&db, GUILD_ID, USER_ID).await?;

        assert_eq!(
            PlayerInfo {
                characters: vec![PlayerCharacter {
                    name: "Ash".into(),
                    species_id: 25,
                    level: 5,
                    experience: 50,
                    stat_channel_id: 200,
                }],
                total_level: 5,
                total_experience: 450,
                character_slots: 2,
                hosted_quest_count: Some(1),
                gm_experience: Some(7),
            },
            result
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_user_has_one_slot_and_no_gm_experience(db: Pool<Sqlite>) -> TestResult {
        let result = load_player_info(&db, GUILD_ID, USER_ID).await?;

        assert!(result.characters.is_empty());
        assert_eq!(1, result.character_slots);
        assert_eq!(Some(0), result.hosted_quest_count);
        assert_eq!(None, result.gm_experience);
        Ok(())
    }
}
