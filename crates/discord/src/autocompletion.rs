//! Suggestions for command parameters.

use crate::game_data_lookup::GameDataLookup;
use crate::persistence;
use crate::pokemon_types::RegularPokemonTypes;
use pokerole_discord_bot::PoiseContext;
use serenity::all::{AutocompleteChoice, CreateAutocompleteResponse};
use std::cmp::Ordering;

// TODO: With the new autocomplete having the option to have values that aren't the strings,
//       we could simplify a lot of the lookup logic by just using the internal ID as value

/// Discord will reject autocompletion attempts with more characters,
/// so we can save some cpu cycles by taking that into account.
const DISCORD_MAX_AUTOCOMPLETION_CHOICES: usize = 25;

fn filter_and_sort<'a>(
    partial: &str,
    commands: impl Iterator<Item = &'a String>,
    minimum_query_length: usize,
) -> CreateAutocompleteResponse {
    if partial.len() < minimum_query_length {
        return CreateAutocompleteResponse::new();
    }

    let lowercase_user_input = &partial.to_lowercase();
    let mut result: Vec<String> = commands
        .filter(move |x| x.to_lowercase().contains(lowercase_user_input))
        .cloned()
        .collect();

    if result.len() > DISCORD_MAX_AUTOCOMPLETION_CHOICES {
        return CreateAutocompleteResponse::new();
    }

    result.sort_by(|a, b| {
        if a.to_lowercase().starts_with(lowercase_user_input) {
            if b.to_lowercase().starts_with(lowercase_user_input) {
                return a.cmp(b);
            }
            return Ordering::Less;
        }
        if b.to_lowercase().starts_with(lowercase_user_input) {
            return Ordering::Greater;
        }

        Ordering::Equal
    });

    CreateAutocompleteResponse::new().set_choices(
        result
            .into_iter()
            .map(AutocompleteChoice::from)
            .collect::<Vec<AutocompleteChoice>>(),
    )
}

pub async fn autocomplete_move<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.move_names.iter(), 2)
}

pub async fn autocomplete_ability<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.ability_names.iter(), 2)
}

pub async fn autocomplete_coc_boon<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.coc_boon_names.iter(), 0)
}

pub async fn autocomplete_pokemon<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.pokemon_names.iter(), 2)
}

pub async fn autocomplete_item<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.item_names.iter(), 2)
}

pub async fn autocomplete_weather<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.weather_names.iter(), 0)
}

pub async fn autocomplete_status_effect<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.status_effects_names.iter(), 0)
}

pub async fn autocomplete_rule<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get() as i64;
    let entries = sqlx::query!("SELECT name FROM guild_rules WHERE guild_id = ?", guild_id)
        .fetch_all(&ctx.data().database)
        .await;

    if let Ok(entries) = entries {
        filter_and_sort(partial, entries.iter().map(|x| &x.name), 0)
    } else {
        CreateAutocompleteResponse::new()
    }
}

/// Lists names for servers the user has been registered on.
pub async fn autocomplete_server_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let user_id = ctx.author().id.get() as i64;
    let known_servers = backend::guild::named_servers_of_user(&ctx.data().database, user_id).await;

    if let Ok(entries) = known_servers {
        filter_and_sort(partial, entries.iter().map(|x| &x.name), 0)
    } else {
        CreateAutocompleteResponse::new()
    }
}

pub async fn autocomplete_nature<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.nature_names.iter(), 0)
}

pub async fn autocomplete_potion<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    filter_and_sort(partial, game_data.potion_names.iter(), 0)
}

pub async fn autocomplete_pokemon_type<'a>(
    _ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    filter_and_sort(partial, RegularPokemonTypes::get_names_vec().iter(), 0)
}

pub async fn autocomplete_character_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get();

    filter_and_sort(
        partial,
        ctx.data()
            .cache
            .get_characters()
            .await
            .iter()
            .filter(|(_, cache_item)| cache_item.guild_id == guild_id)
            .filter(|(_, cache_item)| !cache_item.is_retired)
            .map(|(_, cache_item)| cache_item.get_autocomplete_name()),
        0,
    )
}

pub async fn autocomplete_wallet_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get() as i64;
    let entries = sqlx::query!(
        "SELECT name FROM wallet WHERE wallet.guild_id = ?",
        guild_id
    )
    .fetch_all(&ctx.data().database)
    .await;

    if let Ok(entries) = entries {
        filter_and_sort(partial, entries.iter().map(|x| &x.name), 0)
    } else {
        CreateAutocompleteResponse::new()
    }
}

pub async fn autocomplete_owned_character_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get();
    let author_id = ctx.author().id.get();

    filter_and_sort(
        partial,
        ctx.data()
            .cache
            .get_characters()
            .await
            .iter()
            .filter(|(_, cache_item)| cache_item.user_id == author_id)
            .filter(|(_, cache_item)| cache_item.guild_id == guild_id)
            .filter(|(_, cache_item)| !cache_item.is_retired)
            .map(|(_, cache_item)| cache_item.get_autocomplete_name()),
        0,
    )
}

pub async fn autocomplete_retired_character_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get();

    filter_and_sort(
        partial,
        ctx.data()
            .cache
            .get_characters()
            .await
            .iter()
            .filter(|(_, cache_item)| cache_item.guild_id == guild_id)
            .filter(|(_, cache_item)| cache_item.is_retired)
            .map(|(_, cache_item)| cache_item.get_autocomplete_name()),
        0,
    )
}

pub async fn autocomplete_dataset_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let data = ctx.data();

    filter_and_sort(
        partial,
        persistence::get_user_data_sources(
            &data.database,
            &data.game,
            ctx.author().id.get() as i64,
        )
        .await
        .iter()
        .map(|x| &x.name),
        0,
    )
}

pub async fn autocomplete_currency_name<'a>(
    ctx: PoiseContext<'a>,
    partial: &'a str,
) -> CreateAutocompleteResponse {
    let guild_id = ctx.guild_id().expect("Command should be guild_only!").get() as i64;
    let data = ctx.data();

    filter_and_sort(
        partial,
        persistence::get_all_guild_currency_names(&data.database, guild_id)
            .await
            .iter(),
        0,
    )
}
