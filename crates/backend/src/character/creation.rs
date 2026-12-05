//! Creating characters.

use crate::character::evolution::get_usual_evolution_stage_for_level;
use crate::character::level::calculate_level_from_experience;
use chrono::NaiveDate;
use game_data::GameData;
use game_data::enums::Gender;
use game_data::pokemon::Pokemon;
use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct NewCharacter<'a> {
    pub user_id: i64,
    pub guild_id: i64,
    pub name: &'a str,
    pub gender: Gender,
    pub is_shiny: bool,
    pub experience: i64,
    /// Amount of the server's default currency to start with.
    pub money: i64,
    /// Where the character post is.
    pub channel_id: i64,
    pub message_id: i64,
    pub creation_date: NaiveDate,
}

#[derive(Debug, PartialEq)]
pub struct CreatedCharacter {
    pub id: i64,
    pub currency_emoji: String,
}

/// Creates a character with the minimum stats of the form which fits their level.
///
/// The server and the user have to be registered already.
pub async fn create_character(
    database: &Pool<Sqlite>,
    game_data: &GameData,
    species: &Pokemon,
    new: &NewCharacter<'_>,
) -> Result<CreatedCharacter, CreateCharacterError> {
    let level = calculate_level_from_experience(new.experience);
    let form = get_usual_evolution_stage_for_level(level, species, game_data, None);
    let combat_stats = [
        form.strength.min,
        form.dexterity.min,
        form.vitality.min,
        form.special.min,
        form.insight.min,
    ];

    insert_character(
        database,
        i64::from(species.species_id.0),
        combat_stats.map(i64::from),
        new,
    )
    .await
}

/// `combat_stats` are strength, dexterity, vitality, special and insight.
async fn insert_character(
    database: &Pool<Sqlite>,
    species_id: i64,
    combat_stats: [i64; 5],
    new: &NewCharacter<'_>,
) -> Result<CreatedCharacter, CreateCharacterError> {
    let mut transaction = database.begin().await?;

    let currency = sqlx::query!(
        "SELECT currency.id AS id, currency.emoji AS emoji FROM guild \
         JOIN currency ON currency.id = guild.default_currency_id \
         WHERE guild.id = ?",
        new.guild_id
    )
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(CreateCharacterError::NoDefaultCurrency)?;

    let phenotype = new.gender as i64;
    let [strength, dexterity, vitality, special, insight] = combat_stats;
    let id = sqlx::query!(
        "INSERT INTO character (user_id, guild_id, name, stat_message_id, stat_channel_id, creation_date, experience, species_api_id, is_shiny, phenotype, \
         stat_strength, stat_dexterity, stat_vitality, stat_special, stat_insight) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        new.user_id,
        new.guild_id,
        new.name,
        new.message_id,
        new.channel_id,
        new.creation_date,
        new.experience,
        species_id,
        new.is_shiny,
        phenotype,
        strength,
        dexterity,
        vitality,
        special,
        insight,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(database_error) if database_error.is_unique_violation() => {
            CreateCharacterError::NameTaken
        }
        _ => CreateCharacterError::Database(e),
    })?
    .last_insert_rowid();

    sqlx::query!(
        "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
        id,
        currency.id,
        new.money
    )
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(CreatedCharacter {
        id,
        currency_emoji: currency.emoji,
    })
}

#[derive(Debug)]
pub enum CreateCharacterError {
    /// This player already has a character of this name on this server.
    NameTaken,
    NoDefaultCurrency,
    Database(sqlx::Error),
}

impl fmt::Display for CreateCharacterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateCharacterError::NameTaken => write!(f, "name already taken"),
            CreateCharacterError::NoDefaultCurrency => write!(f, "no default currency"),
            CreateCharacterError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for CreateCharacterError {}

impl From<sqlx::Error> for CreateCharacterError {
    fn from(value: sqlx::Error) -> Self {
        CreateCharacterError::Database(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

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
        sqlx::query!("INSERT INTO currency (id, guild_id, name, emoji) VALUES (4, 2, 'Poke', 'P')")
            .execute(db)
            .await?;
        sqlx::query!("UPDATE guild SET default_currency_id = 4 WHERE id = 2")
            .execute(db)
            .await?;
        Ok(())
    }

    fn ash() -> NewCharacter<'static> {
        NewCharacter {
            user_id: 1,
            guild_id: 2,
            name: "Ash",
            gender: Gender::Female,
            is_shiny: true,
            experience: 150,
            money: 500,
            channel_id: 42,
            message_id: 43,
            creation_date: NaiveDate::default(),
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn creates_a_character_with_money(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;

        let created = insert_character(&db, 25, [1, 2, 3, 4, 5], &ash()).await?;

        assert_eq!("P", created.currency_emoji);
        let record = sqlx::query!(
            "SELECT experience, stat_channel_id, stat_insight FROM character WHERE id = ?",
            created.id
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(150, record.experience);
        assert_eq!(42, record.stat_channel_id);
        assert_eq!(5, record.stat_insight);
        let money = sqlx::query!(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = 4",
            created.id
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(500, money.amount);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn names_are_unique_per_player(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        insert_character(&db, 25, [1; 5], &ash()).await?;

        let result = insert_character(&db, 25, [1; 5], &ash()).await;

        assert!(matches!(result, Err(CreateCharacterError::NameTaken)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn nothing_is_created_without_a_default_currency(db: Pool<Sqlite>) -> TestResult {
        setup(&db).await?;
        sqlx::query!("UPDATE guild SET default_currency_id = NULL")
            .execute(&db)
            .await?;

        let result = insert_character(&db, 25, [1; 5], &ash()).await;

        assert!(matches!(
            result,
            Err(CreateCharacterError::NoDefaultCurrency)
        ));
        let count = sqlx::query!("SELECT COUNT(*) AS count FROM character")
            .fetch_one(&db)
            .await?;
        assert_eq!(0, count.count);
        Ok(())
    }
}
