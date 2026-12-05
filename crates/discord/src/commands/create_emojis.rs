//! `/create_emojis`

use crate::choices::GenderChoice;
use crate::emoji_creation::create_emojis_for_pokemon;
use game_data::enums::Gender;
use pokerole_discord_bot::{
    Error, PoiseContext, autocomplete_pokemon, pokemon_from_autocomplete_string, send_error,
};

/// Creates new emojis!
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_emojis(
    ctx: PoiseContext<'_>,
    #[description = "Which Pokemon?"]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
    #[description = "Which phenotype?"] gender: GenderChoice,
    #[description = "Does it glow in the dark?"] is_shiny: bool,
) -> Result<(), Error> {
    let gender = Gender::from(gender);
    let pokemon = pokemon_from_autocomplete_string(&ctx, &name).await?;
    if pokemon.is_custom {
        let _ = send_error(&ctx, "Cannot create emojis for a custom Pokémon. Duh.").await;
    }

    let created_emojis = create_emojis_for_pokemon(&ctx, pokemon, &gender, is_shiny).await;
    if created_emojis == 0 {
        let _ = send_error(&ctx, "Emojis for this Pokémon already seem to exist!").await;
    }

    Ok(())
}
