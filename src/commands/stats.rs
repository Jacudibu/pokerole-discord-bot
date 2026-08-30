use crate::commands::Error;
use crate::commands::autocompletion::autocomplete_pokemon;
use crate::shared::PoiseContext;
use crate::shared::response_builders::build_poke_stats_response;
use poise::CreateReply;
use std::default::Default;

async fn print_poke_stats(ctx: PoiseContext<'_>, name: String) -> Result<(), Error> {
    let (content, components) = build_poke_stats_response(
        ctx.serenity_context(),
        &ctx.data().game,
        ctx.author().id,
        ctx.guild().map(|x| x.id),
        &ctx.data().database,
        &name,
    )
    .await?;

    ctx.send(
        CreateReply::default()
            .content(content)
            .components(components),
    )
    .await?;

    Ok(())
}

/// Display Pokémon stats. Same as /stats.
#[poise::command(slash_command)]
pub async fn pokemon(
    ctx: PoiseContext<'_>,
    #[description = "Which Pokemon?"]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
) -> Result<(), Error> {
    print_poke_stats(ctx, name).await
}

/// Display Pokémon stats. Same as /pokemon
#[poise::command(slash_command)]
pub async fn stats(
    ctx: PoiseContext<'_>,
    #[description = "Which Pokemon?"]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
) -> Result<(), Error> {
    print_poke_stats(ctx, name).await
}
