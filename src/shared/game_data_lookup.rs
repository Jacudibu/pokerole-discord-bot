use crate::shared::PoiseContext;
use crate::shared::errors::ParseError;
use crate::shared::game_data::pokemon::Pokemon;
use crate::shared::game_data::{GameData, MultiSourceGameData};
use serenity::all::{ComponentInteraction, GuildId, UserId};
use sqlx::{Pool, Sqlite};

/// Picks the dataset which applies to a guild or user.
/// This needs the database and Discord types, so it is not part of the game data itself.
#[allow(async_fn_in_trait)]
pub trait GameDataLookup {
    async fn get(
        &self,
        guild_id: Option<GuildId>,
        user_id: UserId,
        database: &Pool<Sqlite>,
    ) -> &GameData;

    async fn get_by_context(&self, ctx: &PoiseContext<'_>) -> &GameData;

    async fn get_by_interaction(
        &self,
        interaction: &&ComponentInteraction,
        database: &Pool<Sqlite>,
    ) -> &GameData;

    async fn get_pokemon_by_name<'a>(
        &'a self,
        user_id: UserId,
        guild_id: Option<GuildId>,
        database: &'a Pool<Sqlite>,
        name: &String,
    ) -> Result<&'a Pokemon, ParseError>;
}

impl GameDataLookup for MultiSourceGameData {
    async fn get(
        &self,
        guild_id: Option<GuildId>,
        user_id: UserId,
        database: &Pool<Sqlite>,
    ) -> &GameData {
        let custom_data_id = if let Some(guild_id) = guild_id {
            let guild_id = guild_id.get() as i64;
            if let Ok(record) =
                sqlx::query!("SELECT data_source_id FROM guild WHERE id = ?", guild_id)
                    .fetch_one(database)
                    .await
            {
                if let Some(data_source_id) = record.data_source_id {
                    data_source_id
                } else {
                    guild_id
                }
            } else {
                guild_id
            }
        } else {
            let user_id = user_id.get() as i64;
            if let Ok(record) =
                sqlx::query!("SELECT last_data_source_id FROM user WHERE id = ?", user_id)
                    .fetch_one(database)
                    .await
            {
                if let Some(last_data_source) = record.last_data_source_id {
                    last_data_source
                } else {
                    0
                }
            } else {
                0
            }
        };

        if let Some(data) = self.custom_data.get(&custom_data_id) {
            data
        } else {
            &self.base_data
        }
    }

    async fn get_by_context(&self, ctx: &PoiseContext<'_>) -> &GameData {
        self.get(ctx.guild_id(), ctx.author().id, &ctx.data().database)
            .await
    }

    async fn get_by_interaction(
        &self,
        interaction: &&ComponentInteraction,
        database: &Pool<Sqlite>,
    ) -> &GameData {
        self.get(interaction.guild_id, interaction.user.id, database)
            .await
    }

    async fn get_pokemon_by_name<'a>(
        &'a self,
        user_id: UserId,
        guild_id: Option<GuildId>,
        database: &'a Pool<Sqlite>,
        name: &String,
    ) -> Result<&'a Pokemon, ParseError> {
        let pokemon = self
            .get(guild_id, user_id, database)
            .await
            .pokemon
            .get(&name.to_lowercase());
        if let Some(pokemon) = pokemon {
            Ok(pokemon)
        } else {
            Err(ParseError::new(std::format!(
                "Unable to find a Pokémon named **{}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?",
                name
            )))
        }
    }
}
