//! `/edit_guild`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{autocomplete_currency_name, autocomplete_dataset_name};
use crate::choices::{LimitBreakRuleChoice, SlotFormulaChoice};
use crate::input_validation::validate_user_input;
use crate::lookups::ensure_guild_exists;
use crate::persistence::get_user_data_sources;
use crate::role_permissions::does_role_have_dangerous_permissions;
use crate::{Error, PoiseContext};
use backend::errors::{CommandInvocationError, ParseError, ValidationError};
use backend::guild::settings;
use backend::money::currency;
use backend::money::currency::DeleteCurrencyError;
use poise::{ChoiceParameter, CreateReply};
use serenity::all::{Channel, Emoji, Role};

/// Configure this server.
#[poise::command(
    slash_command,
    guild_only,
    subcommands(
        "dataset",
        "name",
        "action_log_channel",
        "default_role",
        "character_slot_formula",
        "limit_break_rule",
        "currency"
    ),
    subcommand_required,
    default_member_permissions = "ADMINISTRATOR",
    required_permissions = "ADMINISTRATOR"
)]
pub async fn edit_guild(_: PoiseContext<'_>) -> Result<(), Error> {
    Ok(())
}

/// Set which dataset should be used. Only datasets of servers in which you got a character are shown.
#[poise::command(slash_command)]
async fn dataset(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_dataset_name"]
    #[description = "The name of the dataset."]
    dataset_name: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    let data = ctx.data();
    let datasets =
        get_user_data_sources(&data.database, &data.game, ctx.author().id.get() as i64).await;

    let Some(selected) = datasets.iter().find(|x| x.name == dataset_name) else {
        let _ = reply(&ctx, "Unable to find a dataset with that name!").await;
        return Err(
            ParseError::new(format!("Unable to find a dataset named {dataset_name}.")).into(),
        );
    };

    settings::set_dataset(&data.database, guild_id, selected.id).await?;

    let _ = reply(
        &ctx,
        format!("The dataset has been successfully set to {}", selected.name),
    )
    .await;
    Ok(())
}

/// Set the name of this Guild in the database. Required to use your own custom datasets.
#[poise::command(slash_command)]
async fn name(ctx: PoiseContext<'_>, name: String) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    settings::set_name(&ctx.data().database, guild_id, &name).await?;

    let _ = reply(&ctx, format!("Guild name has been set to {}", name)).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Guild Name has been set to **{name}**"),
    )
    .await;

    Ok(())
}

/// Set where all database actions should be logged. Leave channel empty to stop logging there.
#[poise::command(slash_command)]
async fn action_log_channel(ctx: PoiseContext<'_>, channel: Option<Channel>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    settings::set_action_log_channel(
        &ctx.data().database,
        guild_id,
        channel.clone().map(|x| x.id().get() as i64),
    )
    .await?;

    if let Some(channel) = channel {
        let _ = reply(
            &ctx,
            format!("Guild action log channel has been set to {}", channel),
        )
        .await;
    } else {
        let _ = reply(
            &ctx,
            "Guild action log channel has been removed.".to_string(),
        )
        .await;
    }

    log_action(&ActionType::GuildSetup,
               LogActionArguments::triggered_by_user(&ctx),
               "The action log channel has been set to this lovely place here. I recommend muting this channel, lul.").await;

    Ok(())
}

/// Set a default role for new server members. Leave the role empty to stop setting default roles.
#[poise::command(slash_command)]
async fn default_role(ctx: PoiseContext<'_>, role: Option<Role>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    if role
        .as_ref()
        .is_some_and(does_role_have_dangerous_permissions)
    {
        return Err(ValidationError::new(
            "That role has moderation or admin permissions, so it can't be handed out automatically.",
        )
        .into());
    }

    settings::set_default_role(
        &ctx.data().database,
        guild_id,
        role.clone().map(|x| x.id.get() as i64),
    )
    .await?;

    if let Some(role) = role {
        let message = format!("Guild default role has been set to {}", role);
        let _ = reply(&ctx, &message).await;
        log_action(
            &ActionType::GuildSetup,
            LogActionArguments::triggered_by_user(&ctx),
            message,
        )
        .await;
    } else {
        let message = "Guild default role has been removed.";
        let _ = reply(&ctx, message).await;
        log_action(
            &ActionType::GuildSetup,
            LogActionArguments::triggered_by_user(&ctx),
            message,
        )
        .await;
    }

    Ok(())
}

/// Set how many character slots players get based on the total level of their characters.
#[poise::command(slash_command)]
async fn character_slot_formula(
    ctx: PoiseContext<'_>,
    #[description = "How should character slots be calculated?"] formula: SlotFormulaChoice,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    settings::set_character_slot_formula(&ctx.data().database, guild_id, formula.into()).await?;

    let message = format!(
        "Character slot formula has been set to **{}**",
        formula.name()
    );
    let _ = reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    Ok(())
}

/// Set how the cost of limit breaks increases.
#[poise::command(slash_command)]
async fn limit_break_rule(
    ctx: PoiseContext<'_>,
    #[description = "Which stats get more expensive after a limit break?"]
    rule: LimitBreakRuleChoice,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    settings::set_limit_break_rule(&ctx.data().database, guild_id, rule.into()).await?;

    let message = format!("Limit break rule has been set to **{}**", rule.name());
    let _ = reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    Ok(())
}

/// Configure the currencies available to characters on this server.
#[poise::command(
    slash_command,
    guild_only,
    subcommands("create", "edit", "delete"),
    subcommand_required,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn currency(_: PoiseContext<'_>) -> Result<(), Error> {
    Ok(())
}

const MAX_CURRENCY_NAME_LENGTH: usize = 32;

/// Create a new currency for this server.
#[poise::command(slash_command)]
pub async fn create(ctx: PoiseContext<'_>, name: String, emoji: Emoji) -> Result<(), Error> {
    validate_user_input(&name, MAX_CURRENCY_NAME_LENGTH).map_err(CommandInvocationError::new)?;

    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    currency::create_currency(&ctx.data().database, guild_id, &name, &emoji.to_string()).await?;

    let message = format!("Created currency **{emoji} {name}**");
    let _ = reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    Ok(())
}

/// Edit an existing currency.
#[poise::command(slash_command)]
pub async fn edit(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    new_name: String,
    new_emoji: Emoji,
) -> Result<(), Error> {
    validate_user_input(&new_name, MAX_CURRENCY_NAME_LENGTH)
        .map_err(CommandInvocationError::new)?;

    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let existing = currency::get_currency(&ctx.data().database, guild_id, &currency).await?;

    currency::update_currency(
        &ctx.data().database,
        existing.id,
        &new_name,
        &new_emoji.to_string(),
    )
    .await?;

    let message = format!(
        "Renamed currency {}{} to **{new_emoji}{new_name}**",
        existing.emoji, existing.name
    );
    let _ = reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    Ok(())
}

/// Delete a currency. THIS CANNOT BE UNDONE.
#[poise::command(slash_command)]
pub async fn delete(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let existing = currency::get_currency(&ctx.data().database, guild_id, &currency).await?;

    currency::delete_currency(&ctx.data().database, guild_id, existing.id)
        .await
        .map_err(delete_currency_error)?;

    let message = format!("Deleted currency {}{}.", existing.emoji, existing.name);
    let _ = reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    Ok(())
}

/// Only database failures are logged, the rest are the user's mistakes.
fn delete_currency_error(error: DeleteCurrencyError) -> Error {
    let result = CommandInvocationError::new(error.to_string());
    match error {
        DeleteCurrencyError::Database(_) => result.should_be_logged().into(),
        DeleteCurrencyError::UnknownCurrency
        | DeleteCurrencyError::IsDefault
        | DeleteCurrencyError::StillHeld(_) => result.into(),
    }
}

async fn reply(ctx: &PoiseContext<'_>, content: impl Into<String>) -> Result<(), Error> {
    ctx.send(CreateReply::default().content(content).ephemeral(true))
        .await?;
    Ok(())
}
