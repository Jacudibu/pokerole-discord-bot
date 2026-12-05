//! Changing the data of a character, one aspect at a time.
//!
//! The stats depend on the species, or on the stat override if there is one. Whenever the
//! species which decides them changes, they are reset.

use crate::character::stat_reset::{ResetStatsError, reset_stats};
use crate::character::terastallization::TeraType;
use game_data::GameData;
use game_data::enums::Gender;
use sqlx::{AssertSqlSafe, Pool, Sqlite};
use std::fmt;

/// What decides how a character looks.
#[derive(Debug, PartialEq)]
pub struct Appearance {
    pub species_id: i64,
    pub gender: Gender,
    pub is_shiny: bool,
}

pub async fn appearance(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<Appearance, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT species_api_id, phenotype, is_shiny FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;

    Ok(Appearance {
        species_id: record.species_api_id,
        gender: Gender::from_phenotype(record.phenotype),
        is_shiny: record.is_shiny,
    })
}

pub async fn rename(
    database: &Pool<Sqlite>,
    character_id: i64,
    name: &str,
) -> Result<(), EditError> {
    sqlx::query!(
        "UPDATE character SET name = ? WHERE id = ?",
        name,
        character_id
    )
    .execute(database)
    .await
    .map_err(name_taken_or_database)?;
    Ok(())
}

/// The new owner has to be registered already.
pub async fn set_owner(
    database: &Pool<Sqlite>,
    character_id: i64,
    user_id: i64,
) -> Result<(), EditError> {
    sqlx::query!(
        "UPDATE character SET user_id = ? WHERE id = ?",
        user_id,
        character_id
    )
    .execute(database)
    .await
    .map_err(name_taken_or_database)?;
    Ok(())
}

pub async fn set_shiny(
    database: &Pool<Sqlite>,
    character_id: i64,
    is_shiny: bool,
) -> Result<(), EditError> {
    sqlx::query!(
        "UPDATE character SET is_shiny = ? WHERE id = ?",
        is_shiny,
        character_id
    )
    .execute(database)
    .await?;
    Ok(())
}

/// Sets how many charges of a type the character has unlocked.
pub async fn set_tera_charges(
    database: &Pool<Sqlite>,
    character_id: i64,
    tera_type: TeraType,
    count: i64,
) -> Result<(), EditError> {
    // The column name comes from an enum, so it is safe to use.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE character SET tera_unlocked_{} = ? WHERE id = ?",
        tera_type.column_suffix()
    )))
    .bind(count)
    .bind(character_id)
    .execute(database)
    .await?;
    Ok(())
}

/// Whether the stats have been reset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stats {
    Kept,
    Reset,
}

/// Changes the species. A stat override stays, and then so do the stats.
pub async fn set_species(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
    species_id: i64,
) -> Result<Stats, EditError> {
    let stats = save_species(database, character_id, species_id).await?;
    reset_if_needed(database, game_data, character_id, stats).await
}

/// Takes the stats from the given species from now on.
pub async fn set_stat_override(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
    species_id: i64,
) -> Result<Stats, EditError> {
    let stats = save_stat_override(database, character_id, Some(species_id)).await?;
    reset_if_needed(database, game_data, character_id, stats).await
}

/// Takes the stats from the character's own species again.
pub async fn remove_stat_override(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
) -> Result<Stats, EditError> {
    let stats = save_stat_override(database, character_id, None).await?;
    reset_if_needed(database, game_data, character_id, stats).await
}

/// Returns what has to happen to the stats.
async fn save_species(
    database: &Pool<Sqlite>,
    character_id: i64,
    species_id: i64,
) -> Result<Stats, EditError> {
    let record = sqlx::query!(
        "SELECT species_api_id, species_override_for_stats FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    if record.species_api_id == species_id {
        return Err(EditError::NoChange);
    }

    sqlx::query!(
        "UPDATE character SET species_api_id = ? WHERE id = ?",
        species_id,
        character_id
    )
    .execute(database)
    .await?;

    Ok(match record.species_override_for_stats {
        Some(_) => Stats::Kept,
        None => Stats::Reset,
    })
}

/// Returns what has to happen to the stats.
async fn save_stat_override(
    database: &Pool<Sqlite>,
    character_id: i64,
    species_id: Option<i64>,
) -> Result<Stats, EditError> {
    let record = sqlx::query!(
        "SELECT species_override_for_stats FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    if record.species_override_for_stats == species_id {
        return Err(EditError::NoChange);
    }

    sqlx::query!(
        "UPDATE character SET species_override_for_stats = ? WHERE id = ?",
        species_id,
        character_id
    )
    .execute(database)
    .await?;
    Ok(Stats::Reset)
}

async fn reset_if_needed(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
    stats: Stats,
) -> Result<Stats, EditError> {
    if stats == Stats::Reset {
        reset_stats(database, game_data, character_id)
            .await
            .map_err(EditError::StatReset)?;
    }
    Ok(stats)
}

fn name_taken_or_database(error: sqlx::Error) -> EditError {
    match &error {
        sqlx::Error::Database(database_error) if database_error.is_unique_violation() => {
            EditError::NameTaken
        }
        _ => EditError::Database(error),
    }
}

#[derive(Debug)]
pub enum EditError {
    /// The character already is like that.
    NoChange,
    /// The owner already has a character of this name on this server.
    NameTaken,
    /// The change itself has been saved.
    StatReset(ResetStatsError),
    Database(sqlx::Error),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::NoChange => write!(f, "nothing to change"),
            EditError::NameTaken => write!(f, "name already taken"),
            EditError::StatReset(e) => write!(f, "stat reset failed: {e}"),
            EditError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<sqlx::Error> for EditError {
    fn from(value: sqlx::Error) -> Self {
        EditError::Database(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Character 3 "Ash" of species 25, and character 4 "Misty", both of user 1.
    async fn setup(db: &Pool<Sqlite>) -> TestResult {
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
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id) \
             VALUES (3, 1, 2, 'Ash', 0, 0, 0, 25), (4, 1, 2, 'Misty', 0, 0, 0, 25)"
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn names_stay_unique(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;

        rename(&db, 3, "Brock").await?;
        let taken = rename(&db, 3, "Misty").await;

        assert!(matches!(taken, Err(EditError::NameTaken)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_species_change_keeps_the_override_and_the_stats(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        assert_eq!(Stats::Reset, save_stat_override(&db, 3, Some(26)).await?);

        // No game data is needed, as nothing gets reset.
        let stats = set_species(&db, &GameData::default(), 3, 26).await?;

        assert_eq!(Stats::Kept, stats);
        let record = sqlx::query!(
            "SELECT species_api_id, species_override_for_stats FROM character WHERE id = 3"
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(26, record.species_api_id);
        assert_eq!(Some(26), record.species_override_for_stats);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn stats_are_reset_when_their_species_changes(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;

        assert_eq!(Stats::Reset, save_species(&db, 3, 26).await?);
        assert_eq!(Stats::Reset, save_stat_override(&db, 3, Some(27)).await?);
        assert_eq!(Stats::Reset, save_stat_override(&db, 3, None).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn changing_nothing_is_rejected(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;

        let species = save_species(&db, 3, 25).await;
        let stat_override = save_stat_override(&db, 3, None).await;

        assert!(matches!(species, Err(EditError::NoChange)));
        assert!(matches!(stat_override, Err(EditError::NoChange)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sets_tera_charges(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;

        set_tera_charges(&db, 3, TeraType::Water, 2).await?;

        let record = sqlx::query!("SELECT tera_unlocked_water FROM character WHERE id = 3")
            .fetch_one(&db)
            .await?;
        assert_eq!(2, record.tera_unlocked_water);
        Ok(())
    }
}
