//! Which Pokémon emojis a server has.

use game_data::enums::Gender;
use game_data::pokemon::Pokemon;
use sqlx::{Pool, Sqlite};

#[derive(Debug, Clone, Copy)]
pub struct EmojiKey {
    pub guild_id: i64,
    pub species_api_id: i64,
    pub is_female: bool,
    pub is_shiny: bool,
    pub is_animated: bool,
}

impl EmojiKey {
    /// None for Pokémon without species data, which can't have emojis.
    pub fn new(
        guild_id: i64,
        pokemon: &Pokemon,
        gender: Gender,
        is_shiny: bool,
        is_animated: bool,
    ) -> Option<Self> {
        let species_data = pokemon.species_data.as_ref()?;
        Some(Self {
            guild_id,
            species_api_id: i64::from(pokemon.species_id.0),
            is_female: species_data.has_gender_differences && gender == Gender::Female,
            is_shiny,
            is_animated,
        })
    }
}

pub async fn emoji_exists(database: &Pool<Sqlite>, key: EmojiKey) -> Result<bool, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT COUNT(*) as count FROM emoji WHERE species_api_id = ? AND guild_id = ? AND is_female = ? AND is_shiny = ? AND is_animated = ?",
        key.species_api_id,
        key.guild_id,
        key.is_female,
        key.is_shiny,
        key.is_animated
    )
    .fetch_one(database)
    .await?;
    Ok(record.count > 0)
}

pub async fn store_emoji(
    database: &Pool<Sqlite>,
    key: EmojiKey,
    discord_string: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO emoji (species_api_id, guild_id, is_female, is_shiny, is_animated, discord_string) VALUES (?, ?, ?, ?, ?, ?)",
        key.species_api_id,
        key.guild_id,
        key.is_female,
        key.is_shiny,
        key.is_animated,
        discord_string
    )
    .execute(database)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn stored_emojis_are_found(db: Pool<Sqlite>) -> Result<(), sqlx::Error> {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        let key = EmojiKey {
            guild_id: 1,
            species_api_id: 25,
            is_female: false,
            is_shiny: false,
            is_animated: false,
        };

        assert!(!emoji_exists(&db, key).await?);
        store_emoji(&db, key, "<:pikachu:1>").await?;
        assert!(emoji_exists(&db, key).await?);
        let shiny = EmojiKey {
            is_shiny: true,
            ..key
        };
        assert!(!emoji_exists(&db, shiny).await?);
        Ok(())
    }
}
