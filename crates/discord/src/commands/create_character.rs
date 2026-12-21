//! `/create_character` and its deprecated name `/initialize_character`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_pokemon;
use crate::character_post::update_character_post_with_poise_context;
use crate::choices::GenderChoice;
use crate::emoji_creation::create_emojis_for_pokemon;
use crate::game_data_lookup::GameDataLookup;
use crate::input_validation::validate_user_input;
use crate::lookups::{ensure_guild_exists, ensure_user_exists, pokemon_from_autocomplete_string};
use crate::{Error, PoiseContext};
use backend::character::creation::{
    CreateCharacterError, NewCharacter, create_character as create,
};
use backend::errors::CommandInvocationError;
use poise::CreateReply;
use serenity::all::{CreateMessage, GetMessages, User};

pub(super) const MAX_CHARACTER_NAME_LENGTH: usize = 30;
/// A channel with more messages than this is probably not meant for a character post.
const MAX_MESSAGES_IN_CHANNEL: usize = 10;

/// Create a new character within the database.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_character(
    ctx: PoiseContext<'_>,
    #[description = "Who owns the character?"] player: User,
    #[description = "What's the character's name?"] name: String,
    #[autocomplete = "autocomplete_pokemon"]
    #[description = "What kind of pokemon are you?"]
    pokemon_species: String,
    #[description = "Optional. Does it glow in the dark? Defaults to false."] is_shiny: Option<
        bool,
    >,
    #[description = "Which phenotype?"] gender: GenderChoice,
    #[description = "Optional. Defaults to 0."]
    #[min = 0_i64]
    exp: Option<i64>,
    #[description = "Optional. Defaults to 500."]
    #[min = 0_i64]
    money: Option<i64>,
) -> Result<(), Error> {
    execute(
        ctx,
        player,
        name,
        pokemon_species,
        is_shiny,
        gender,
        exp,
        money,
    )
    .await
}

/// Deprecated. Use create_character instead.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn initialize_character(
    ctx: PoiseContext<'_>,
    #[description = "Who owns the character?"] player: User,
    #[description = "What's the character's name?"] name: String,
    #[autocomplete = "autocomplete_pokemon"]
    #[description = "What kind of pokemon are you?"]
    pokemon_species: String,
    #[description = "Optional. Does it glow in the dark? Defaults to false."] is_shiny: Option<
        bool,
    >,
    #[description = "Which phenotype?"] gender: GenderChoice,
    #[description = "Optional. Defaults to 0."]
    #[min = 0_i64]
    exp: Option<i64>,
    #[description = "Optional. Defaults to 500."]
    #[min = 0_i64]
    money: Option<i64>,
) -> Result<(), Error> {
    execute(
        ctx,
        player,
        name,
        pokemon_species,
        is_shiny,
        gender,
        exp,
        money,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn execute(
    ctx: PoiseContext<'_>,
    player: User,
    name: String,
    pokemon_species: String,
    is_shiny: Option<bool>,
    gender: GenderChoice,
    exp: Option<i64>,
    money: Option<i64>,
) -> Result<(), Error> {
    validate_user_input(&name, MAX_CHARACTER_NAME_LENGTH).map_err(CommandInvocationError::new)?;

    let user_id = player.id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;
    ensure_user_exists(&ctx, user_id, guild_id).await;

    let species = pokemon_from_autocomplete_string(&ctx, &pokemon_species).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    let database = &ctx.data().database;

    let message = ctx
        .channel_id()
        .send_message(
            ctx,
            CreateMessage::new().content(
                "[Placeholder. This should get replaced or deleted within a couple seconds.]",
            ),
        )
        .await?;

    // If the messages can't be read, the character is created anyway.
    if let Ok(messages) = ctx.channel_id().messages(ctx, GetMessages::new()).await
        && messages.len() > MAX_MESSAGES_IN_CHANNEL
    {
        message.delete(ctx).await?;
        return Err(CommandInvocationError::new(
            "Seems like there's already been a looot of messages been sent in this channel! Cannot create a character here, that seems wrong.",
        )
        .into());
    }

    let new = NewCharacter {
        user_id,
        guild_id,
        name: &name,
        gender: gender.into(),
        is_shiny: is_shiny.unwrap_or(false),
        experience: exp.unwrap_or(0),
        money: money.unwrap_or(500),
        channel_id: message.channel_id.get() as i64,
        message_id: message.id.get() as i64,
        creation_date: chrono::Utc::now().date_naive(),
    };
    let created = match create(database, game_data, species, &new).await {
        Ok(created) => created,
        Err(e) => {
            message.delete(ctx).await?;
            return Err(render_error(&e).into());
        }
    };

    create_emojis_for_pokemon(&ctx, species, &new.gender, new.is_shiny).await;
    ctx.send(
        CreateReply::default()
            .content("Character has been successfully created!")
            .ephemeral(true),
    )
    .await?;
    update_character_post_with_poise_context(&ctx, created.id).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        format!(
            "Initialized character {} ({}) with {} {} and {} exp.",
            name, species.name, new.money, created.currency_emoji, new.experience
        ),
    )
    .await;
    ctx.data().cache.update_character_names(database).await;
    Ok(())
}

fn render_error(error: &CreateCharacterError) -> CommandInvocationError {
    match error {
        CreateCharacterError::NameTaken => CommandInvocationError::new(
            "Something went wrong! Does a character with this name already exist for this specific player?",
        ),
        CreateCharacterError::NoDefaultCurrency => CommandInvocationError::new(
            "This server has no default currency. Please report this as a bug if it ever happens.",
        ),
        CreateCharacterError::Database(e) => CommandInvocationError::new(format!(
            "Something went wrong when creating the character: {e}"
        ))
        .should_be_logged(),
    }
}
