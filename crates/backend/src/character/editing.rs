//! Changing the data of a character.
//!
//! [plan_edit] works out what would change, [apply_edit] saves it. In between, the caller can
//! prepare whatever the new data needs.

use crate::character::stat_reset::{ResetStatsError, reset_stats};
use crate::character::terastallization::TeraType;
use game_data::GameData;
use game_data::enums::Gender;
use sqlx::{AssertSqlSafe, Pool, Sqlite};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct SpeciesChoice {
    pub id: i64,
    pub name: String,
}

/// What was asked for. Everything is optional.
#[derive(Debug, Default)]
pub struct EditRequest {
    pub name: Option<String>,
    pub species: Option<SpeciesChoice>,
    /// The species to take the stats from. Choosing the character's own species removes it.
    pub stat_override: Option<SpeciesChoice>,
    pub is_shiny: Option<bool>,
    /// The amount of charges of a type.
    pub tera_charges: Option<(TeraType, i64)>,
    pub new_owner_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Species(String),
    StatOverride(String),
    StatOverrideRemoved,
    Name(String),
    Shiny(bool),
    TeraCharges(TeraType, i64),
    Owner(i64),
}

#[derive(Debug, PartialEq)]
pub struct EditPlan {
    pub changes: Vec<Change>,
    pub species_id: i64,
    pub gender: Gender,
    pub is_shiny: bool,
    /// Whether the character may now look different.
    pub needs_emojis: bool,
    pub resets_stats: bool,
    pub changes_owner: bool,
    name: String,
    stat_override_id: Option<i64>,
    user_id: i64,
}

pub async fn plan_edit(
    database: &Pool<Sqlite>,
    character_id: i64,
    request: EditRequest,
) -> Result<EditPlan, EditError> {
    if request.species.is_some() && request.stat_override.is_some() {
        return Err(EditError::SpeciesAndOverride);
    }

    let record = sqlx::query!(
        "SELECT user_id, name, species_api_id, phenotype, is_shiny, species_override_for_stats FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;

    let mut changes = Vec::new();
    let mut needs_emojis = false;
    let mut resets_stats = false;
    let mut species_id = record.species_api_id;
    let mut stat_override_id = record.species_override_for_stats;

    if let Some(species) = request.species {
        needs_emojis = true;
        species_id = species.id;
        if species.id != record.species_api_id {
            changes.push(Change::Species(species.name));
            // An override keeps deciding the stats.
            resets_stats = stat_override_id.is_none();
        }
        if stat_override_id == Some(species.id) {
            // The stats are already based on the new species.
            stat_override_id = None;
            resets_stats = false;
            changes.push(Change::StatOverrideRemoved);
        }
    }

    if let Some(stat_override) = request.stat_override {
        if stat_override.id != record.species_api_id {
            changes.push(Change::StatOverride(stat_override.name));
            stat_override_id = Some(stat_override.id);
            resets_stats = true;
        } else {
            changes.push(Change::StatOverrideRemoved);
            stat_override_id = None;
        }
    }

    let name = match request.name {
        Some(name) => {
            changes.push(Change::Name(name.clone()));
            name
        }
        None => record.name,
    };

    if let Some(is_shiny) = request.is_shiny {
        changes.push(Change::Shiny(is_shiny));
        needs_emojis = true;
    }

    if let Some((tera_type, count)) = request.tera_charges {
        changes.push(Change::TeraCharges(tera_type, count));
    }

    if let Some(new_owner_id) = request.new_owner_id {
        changes.push(Change::Owner(new_owner_id));
    }

    if changes.is_empty() {
        return Err(EditError::NoChanges);
    }

    Ok(EditPlan {
        changes,
        species_id,
        gender: Gender::from_phenotype(record.phenotype),
        is_shiny: request.is_shiny.unwrap_or(record.is_shiny),
        needs_emojis,
        resets_stats,
        changes_owner: request.new_owner_id.is_some(),
        name,
        stat_override_id,
        user_id: request.new_owner_id.unwrap_or(record.user_id),
    })
}

/// Saves the planned changes. A new owner has to be registered already.
///
/// Stats are reset after the other changes have been saved.
pub async fn apply_edit(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
    plan: &EditPlan,
) -> Result<(), EditError> {
    let mut transaction = database.begin().await?;
    sqlx::query!(
        "UPDATE character SET name = ?, species_api_id = ?, species_override_for_stats = ?, is_shiny = ?, user_id = ? WHERE id = ?",
        plan.name,
        plan.species_id,
        plan.stat_override_id,
        plan.is_shiny,
        plan.user_id,
        character_id,
    )
    .execute(&mut *transaction)
    .await?;

    for change in &plan.changes {
        if let Change::TeraCharges(tera_type, count) = change {
            // The column name comes from an enum, so it is safe to use.
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE character SET tera_unlocked_{} = ? WHERE id = ?",
                tera_type.column_suffix()
            )))
            .bind(count)
            .bind(character_id)
            .execute(&mut *transaction)
            .await?;
        }
    }
    transaction.commit().await?;

    if plan.resets_stats {
        reset_stats(database, game_data, character_id)
            .await
            .map_err(EditError::StatReset)?;
    }
    Ok(())
}

#[derive(Debug)]
pub enum EditError {
    /// Changing the species and its override at once is not supported.
    SpeciesAndOverride,
    NoChanges,
    /// Everything else has been saved.
    StatReset(ResetStatsError),
    Database(sqlx::Error),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::SpeciesAndOverride => write!(f, "species and override changed at once"),
            EditError::NoChanges => write!(f, "no changes requested"),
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

    /// Character 3 of species 25, taking its stats from species 26.
    async fn setup(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (1), (5)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO guild (id) VALUES (2)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (1, 2), (5, 2)")
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id, species_override_for_stats) \
             VALUES (3, 1, 2, 'Ash', 0, 0, 0, 25, 26)"
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn species(id: i64) -> Option<SpeciesChoice> {
        Some(SpeciesChoice {
            id,
            name: format!("Species {id}"),
        })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn saves_the_planned_changes(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        let request = EditRequest {
            name: Some("Misty".to_string()),
            is_shiny: Some(true),
            tera_charges: Some((TeraType::Water, 2)),
            new_owner_id: Some(5),
            ..Default::default()
        };

        let plan = plan_edit(&db, 3, request).await?;
        assert_eq!(
            (true, false, true),
            (plan.needs_emojis, plan.resets_stats, plan.changes_owner)
        );
        apply_edit(&db, &GameData::default(), 3, &plan).await?;

        let record = sqlx::query!(
            "SELECT name, user_id, is_shiny, tera_unlocked_water, species_override_for_stats FROM character WHERE id = 3"
        )
        .fetch_one(&db)
        .await?;
        assert_eq!("Misty", record.name);
        assert_eq!(5, record.user_id);
        assert!(record.is_shiny);
        assert_eq!(2, record.tera_unlocked_water);
        assert_eq!(Some(26), record.species_override_for_stats);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn evolving_into_the_override_removes_it_without_a_reset(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        let request = EditRequest {
            species: species(26),
            ..Default::default()
        };

        let plan = plan_edit(&db, 3, request).await?;

        assert_eq!(
            vec![
                Change::Species("Species 26".to_string()),
                Change::StatOverrideRemoved
            ],
            plan.changes
        );
        assert_eq!((26, None), (plan.species_id, plan.stat_override_id));
        assert!(!plan.resets_stats);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_new_override_resets_the_stats(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        let request = EditRequest {
            stat_override: species(27),
            ..Default::default()
        };

        let plan = plan_edit(&db, 3, request).await?;

        assert_eq!(Some(27), plan.stat_override_id);
        assert!(plan.resets_stats);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn rejects_requests_which_cannot_be_done(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        let both = EditRequest {
            species: species(26),
            stat_override: species(27),
            ..Default::default()
        };

        let both = plan_edit(&db, 3, both).await;
        let nothing = plan_edit(&db, 3, EditRequest::default()).await;

        assert!(matches!(both, Err(EditError::SpeciesAndOverride)));
        assert!(matches!(nothing, Err(EditError::NoChanges)));
        Ok(())
    }
}
