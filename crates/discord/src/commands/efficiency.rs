use crate::autocompletion::autocomplete_pokemon;
use crate::emoji::get_any_pokemon_emoji_with_space;
use crate::lookups::pokemon_from_autocomplete_string;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display a type efficiency table for a specific Pokémon.
#[poise::command(slash_command)]
pub async fn efficiency(
    ctx: PoiseContext<'_>,
    #[description = "The critter for whom you want to know the type efficiencies."]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
) -> Result<(), Error> {
    let pokemon = pokemon_from_autocomplete_string(&ctx, &name).await?;
    let emoji =
        get_any_pokemon_emoji_with_space(ctx.serenity_context(), &ctx.data().database, pokemon)
            .await;
    ctx.say(
        &ctx.data()
            .game
            .type_efficiency
            .get_type_resistances_string(pokemon, emoji),
    )
    .await?;

    Ok(())
}
