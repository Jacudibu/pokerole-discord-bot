//! `/edit_character`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{
    autocomplete_character_name, autocomplete_pokemon, autocomplete_pokemon_type,
};
use crate::cache::CharacterCacheItem;
use crate::character_post::update_character_post_with_poise_context;
use crate::choices::PokemonTypeChoice;
use crate::commands::create_character::MAX_CHARACTER_NAME_LENGTH;
use crate::commands::use_terastallization::into_tera_type;
use crate::emoji_creation::create_emojis_for_pokemon;
use crate::game_data_lookup::GameDataLookup;
use crate::input_validation::validate_user_input;
use crate::lookups::{ensure_user_exists, find_character, pokemon_from_autocomplete_string};
use crate::pokemon_types::RegularPokemonTypes;
use crate::{Error, PoiseContext};
use backend::character::editing::{self, EditError, Stats};
use backend::errors::CommandInvocationError;
use game_data::parser::custom_data::PokemonSpeciesId;
use poise::CreateReply;
use serenity::all::User;

/// Update character data.
#[poise::command(
    slash_command,
    guild_only,
    subcommands(
        "name",
        "species",
        "stat_override",
        "remove_stat_override",
        "shiny",
        "tera_charges",
        "owner"
    ),
    subcommand_required,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn edit_character(_: PoiseContext<'_>) -> Result<(), Error> {
    Ok(())
}

/// Change a character's name.
#[poise::command(slash_command)]
async fn name(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "What should their name be?"] new_name: String,
) -> Result<(), Error> {
    validate_user_input(&new_name, MAX_CHARACTER_NAME_LENGTH)
        .map_err(CommandInvocationError::new)?;
    let character = find(&ctx, &character).await?;
    let database = &ctx.data().database;

    editing::rename(database, character.id, &new_name)
        .await
        .map_err(|e| render_error(&e))?;

    ctx.data().cache.update_character_names(database).await;
    finish(&ctx, &character, format!("name to {new_name}")).await
}

/// Change a character's species. A stat override is kept, without one the stats are reset.
#[poise::command(slash_command)]
async fn species(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "What should their species be?"]
    #[autocomplete = "autocomplete_pokemon"]
    new_species: String,
) -> Result<(), Error> {
    let character = find(&ctx, &character).await?;
    let pokemon = pokemon_from_autocomplete_string(&ctx, &new_species).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    let database = &ctx.data().database;

    let stats = editing::set_species(
        database,
        game_data,
        character.id,
        i64::from(pokemon.species_id.0),
    )
    .await
    .map_err(|e| render_error(&e))?;

    let appearance = editing::appearance(database, character.id).await?;
    create_emojis_for_pokemon(&ctx, pokemon, &appearance.gender, appearance.is_shiny).await;
    let change = format!("species to {}", pokemon.name);
    finish(&ctx, &character, with_stats(change, stats)).await
}

/// Take the stats from another species, e.g. for unevolved mons at high levels. Resets the stats.
#[poise::command(slash_command)]
async fn stat_override(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "From which species should the stats be taken?"]
    #[autocomplete = "autocomplete_pokemon"]
    species: String,
) -> Result<(), Error> {
    let character = find(&ctx, &character).await?;
    let pokemon = pokemon_from_autocomplete_string(&ctx, &species).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    let stats = editing::set_stat_override(
        &ctx.data().database,
        game_data,
        character.id,
        i64::from(pokemon.species_id.0),
    )
    .await
    .map_err(|e| render_error(&e))?;

    let change = format!("species stat override to {}", pokemon.name);
    finish(&ctx, &character, with_stats(change, stats)).await
}

/// Take the stats from the character's own species again. Resets the stats.
#[poise::command(slash_command)]
async fn remove_stat_override(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let character = find(&ctx, &character).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    let stats = editing::remove_stat_override(&ctx.data().database, game_data, character.id)
        .await
        .map_err(|e| render_error(&e))?;

    let change = "species stat override to none".to_string();
    finish(&ctx, &character, with_stats(change, stats)).await
}

/// Change whether a character is shiny.
#[poise::command(slash_command)]
async fn shiny(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "Does it glow in the dark?"] is_shiny: bool,
) -> Result<(), Error> {
    let character = find(&ctx, &character).await?;
    let database = &ctx.data().database;

    editing::set_shiny(database, character.id, is_shiny)
        .await
        .map_err(|e| render_error(&e))?;

    let appearance = editing::appearance(database, character.id).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    let pokemon = game_data
        .pokemon_by_database_id
        .get(&PokemonSpeciesId(appearance.species_id as u16))
        .expect("Species IDs in database should always be valid!");
    create_emojis_for_pokemon(&ctx, pokemon, &appearance.gender, appearance.is_shiny).await;
    finish(&ctx, &character, format!("is_shiny to {is_shiny}")).await
}

/// Set how many Terastallization charges of a type a character has.
#[poise::command(slash_command)]
async fn tera_charges(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "Which type?"]
    #[autocomplete = "autocomplete_pokemon_type"]
    tera_type: PokemonTypeChoice,
    #[description = "How many charges?"]
    #[min = 0_i64]
    count: i64,
) -> Result<(), Error> {
    let tera_type = RegularPokemonTypes::from(tera_type);
    let character = find(&ctx, &character).await?;

    editing::set_tera_charges(
        &ctx.data().database,
        character.id,
        into_tera_type(tera_type),
        count,
    )
    .await
    .map_err(|e| render_error(&e))?;

    let change = format!("{tera_type} Terastallization count to {count}");
    finish(&ctx, &character, change).await
}

/// Transfer a character to another player.
#[poise::command(slash_command)]
async fn owner(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "Who should own them?"] new_owner: User,
) -> Result<(), Error> {
    let character = find(&ctx, &character).await?;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let user_id = new_owner.id.get() as i64;
    ensure_user_exists(&ctx, user_id, guild_id).await;
    let database = &ctx.data().database;

    editing::set_owner(database, character.id, user_id)
        .await
        .map_err(|e| render_error(&e))?;

    ctx.data().cache.update_character_names(database).await;
    finish(&ctx, &character, format!("owner to <@{user_id}>")).await
}

async fn find(ctx: &PoiseContext<'_>, character: &str) -> Result<CharacterCacheItem, Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    Ok(find_character(ctx.data(), guild_id, character).await?)
}

/// Updates the post, logs the change and tells the user about it.
async fn finish(
    ctx: &PoiseContext<'_>,
    character: &CharacterCacheItem,
    change: String,
) -> Result<(), Error> {
    update_character_post_with_poise_context(ctx, character.id).await;
    log_action(
        &ActionType::CharacterEdit,
        LogActionArguments::triggered_by_user(ctx),
        format!("Set {}'s {change}.", character.name),
    )
    .await;
    ctx.send(
        CreateReply::default()
            .content(format!("Updated {}'s {change}.", character.name))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

fn with_stats(change: String, stats: Stats) -> String {
    match stats {
        Stats::Kept => change,
        Stats::Reset => format!("{change}, and reset their stats"),
    }
}

fn render_error(error: &EditError) -> CommandInvocationError {
    match error {
        EditError::NoChange => {
            CommandInvocationError::new("That's already the case, nothing has been changed.")
        }
        EditError::NameTaken => CommandInvocationError::new(
            "This player already has a character with that name on this server.",
        ),
        EditError::StatReset(e) => CommandInvocationError::new(format!(
            "The change has been saved, but resetting the stats failed: {e}"
        ))
        .should_be_logged(),
        EditError::Database(e) => CommandInvocationError::new(format!(
            "Something went wrong when editing the character: {e}"
        ))
        .should_be_logged(),
    }
}
