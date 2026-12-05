//! `/learns`

use crate::autocompletion::autocomplete_pokemon;
use crate::button_building::create_button;
use crate::emoji::get_any_pokemon_emoji_with_space;
use crate::interactions::pokemon_info::{PokemonButton, custom_id};
use crate::lookups::pokemon_from_autocomplete_string;
use game_data::pokemon::Pokemon;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::CreateActionRow;

/// Display Pokemon moves
#[poise::command(slash_command, prefix_command)]
pub async fn learns(
    ctx: PoiseContext<'_>,
    #[description = "Which pokemon?"]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
) -> Result<(), Error> {
    let pokemon = pokemon_from_autocomplete_string(&ctx, &name).await?;
    let emoji =
        get_any_pokemon_emoji_with_space(ctx.serenity_context(), &ctx.data().database, pokemon)
            .await;

    ctx.send(learns_reply(pokemon, emoji)).await?;
    Ok(())
}

pub fn learns_reply(pokemon: &Pokemon, emoji: String) -> CreateReply {
    let button_id = custom_id(PokemonButton::AllMoves, &pokemon.name.to_lowercase());
    CreateReply::default()
        .content(pokemon.build_move_string(emoji))
        .components(vec![CreateActionRow::Buttons(vec![create_button(
            "Show All Learnable Moves",
            &button_id,
            false,
        )])])
}
