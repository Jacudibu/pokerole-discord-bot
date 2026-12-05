//! `/stats` and `/pokemon`. The buttons are handled in `interactions::pokemon_info`.

use crate::autocompletion::autocomplete_pokemon;
use crate::button_building::create_button;
use crate::emoji::get_any_pokemon_emoji_with_space;
use crate::game_data_lookup::GameDataLookup;
use crate::interactions::dataset_select::dataset_selector;
use crate::interactions::pokemon_info::{PokemonButton, custom_id};
use game_data::MultiSourceGameData;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::{Context, CreateActionRow, GuildId, UserId};
use sqlx::{Pool, Sqlite};

/// The content and components of the stats message. Also used when the dataset is switched.
pub async fn build_stats_response(
    ctx: &Context,
    game_data: &MultiSourceGameData,
    user_id: UserId,
    guild_id: Option<GuildId>,
    database: &Pool<Sqlite>,
    name: &str,
) -> Result<(String, Vec<CreateActionRow>), Error> {
    let pokemon = game_data
        .get_pokemon_by_name(user_id, guild_id, database, name)
        .await?;
    let emoji = get_any_pokemon_emoji_with_space(ctx, database, pokemon).await;

    let mut components = Vec::new();
    if let Some(selector) = dataset_selector(game_data, user_id, guild_id, database, name).await {
        components.push(selector);
    }
    components.push(stat_buttons(&pokemon.name.to_lowercase()));

    Ok((pokemon.build_stats_string(emoji), components))
}

fn stat_buttons(name: &str) -> CreateActionRow {
    let button = |label, kind| create_button(label, &custom_id(kind, name), false);
    CreateActionRow::Buttons(vec![
        button("Abilities", PokemonButton::Abilities),
        button("Type Effectiveness", PokemonButton::Efficiency),
        button("Moves", PokemonButton::Moves),
    ])
}

async fn print_poke_stats(ctx: PoiseContext<'_>, name: String) -> Result<(), Error> {
    let (content, components) = build_stats_response(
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
