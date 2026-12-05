//! Setting the stats of a character back to those of a new one.

use crate::character::evolution::stats_form_for_experience;
use game_data::GameData;
use sqlx::{Pool, Sqlite};
use std::fmt;

/// Sets the combat stats to the minimum of the species and the social stats to 1.
pub async fn reset_stats(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
) -> Result<(), ResetStatsError> {
    let record = sqlx::query!(
        "SELECT species_api_id, experience, species_override_for_stats FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;

    let form = stats_form_for_experience(
        game_data,
        record.species_api_id,
        record.experience,
        record.species_override_for_stats,
    )
    .ok_or(ResetStatsError::UnknownSpecies(record.species_api_id))?;

    let combat_stats = [
        form.strength.min,
        form.dexterity.min,
        form.vitality.min,
        form.special.min,
        form.insight.min,
    ];
    write_default_stats(database, character_id, combat_stats.map(i64::from)).await?;
    Ok(())
}

/// `combat_stats` are strength, dexterity, vitality, special and insight.
async fn write_default_stats(
    database: &Pool<Sqlite>,
    character_id: i64,
    combat_stats: [i64; 5],
) -> Result<(), sqlx::Error> {
    let [strength, dexterity, vitality, special, insight] = combat_stats;
    sqlx::query!(
        "UPDATE character SET \
         stat_strength = ?, stat_dexterity = ?, stat_vitality = ?, stat_special = ?, stat_insight = ?, \
         stat_edit_strength = ?, stat_edit_dexterity = ?, stat_edit_vitality = ?, stat_edit_special = ?, stat_edit_insight = ?, \
         stat_tough = 1, stat_cool = 1, stat_beauty = 1, stat_cute = 1, stat_clever = 1, \
         stat_edit_tough = 1, stat_edit_cool = 1, stat_edit_beauty = 1, stat_edit_cute = 1, stat_edit_clever = 1 \
         WHERE id = ?",
        strength,
        dexterity,
        vitality,
        special,
        insight,
        strength,
        dexterity,
        vitality,
        special,
        insight,
        character_id
    )
    .execute(database)
    .await?;
    Ok(())
}

#[derive(Debug)]
pub enum ResetStatsError {
    /// The species of the character is not part of the game data.
    UnknownSpecies(i64),
    Database(sqlx::Error),
}

impl fmt::Display for ResetStatsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResetStatsError::UnknownSpecies(id) => write!(f, "unknown species {id}"),
            ResetStatsError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for ResetStatsError {}

impl From<sqlx::Error> for ResetStatsError {
    fn from(value: sqlx::Error) -> Self {
        ResetStatsError::Database(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    async fn insert_character(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO guild (id) VALUES (2)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (1, 2)")
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id, stat_tough) \
             VALUES (3, 1, 2, 'Ash', 0, 0, 0, 25, 4)"
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn writes_the_default_stats(db: Pool<Sqlite>) -> TestResult {
        insert_character(&db).await?;

        write_default_stats(&db, 3, [2, 3, 1, 4, 5]).await?;

        let record = sqlx::query!(
            "SELECT stat_strength, stat_insight, stat_edit_dexterity, stat_tough, stat_edit_clever \
             FROM character WHERE id = 3"
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(2, record.stat_strength);
        assert_eq!(5, record.stat_insight);
        assert_eq!(3, record.stat_edit_dexterity);
        assert_eq!(1, record.stat_tough);
        assert_eq!(1, record.stat_edit_clever);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_species_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        insert_character(&db).await?;

        let result = reset_stats(&db, &GameData::default(), 3).await;

        assert!(matches!(result, Err(ResetStatsError::UnknownSpecies(25))));
        let record = sqlx::query!("SELECT stat_tough FROM character WHERE id = 3")
            .fetch_one(&db)
            .await?;
        assert_eq!(4, record.stat_tough);
        Ok(())
    }
}
