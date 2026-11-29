use crate::commands::autocompletion::{autocomplete_currency_name, autocomplete_dataset_name};
use crate::commands::{Error, ensure_guild_exists, send_ephemeral_reply};
use crate::shared::action_log::{ActionType, LogActionArguments, log_action};
use crate::shared::errors::{ParseError, ValidationError};
use crate::shared::utility::input_validation::validate_user_input;
use crate::shared::{PoiseContext, permissions, persistence};
use serenity::all::{Emoji, Role};
use serenity::model::channel::Channel;

/// Configure this server.
#[poise::command(
    slash_command,
    guild_only,
    subcommands("dataset", "name", "action_log_channel", "default_role", "currency"),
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
    let datasets = persistence::get_user_data_sources(
        &data.database,
        &data.game,
        ctx.author().id.get() as i64,
    )
    .await;

    let Some(selected) = datasets.iter().find(|x| x.name == dataset_name) else {
        let _ = send_ephemeral_reply(&ctx, "Unable to find a dataset with that name!").await;
        return Err(
            ParseError::new(format!("Unable to find a dataset named {dataset_name}.")).into(),
        );
    };

    if let Err(e) = persistence::set_guild_dataset(&data.database, guild_id, selected.id).await {
        return Err(e.into());
    }

    let _ = send_ephemeral_reply(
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

    if let Err(e) = persistence::set_guild_name(&ctx.data().database, guild_id, name.clone()).await
    {
        return Err(e.into());
    }

    let _ = send_ephemeral_reply(&ctx, format!("Guild name has been set to {}", name)).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Guild Name has been set to **{name}**"),
    )
    .await?;

    Ok(())
}

/// Set where all database actions should be logged. Leave channel empty to stop logging there.
#[poise::command(slash_command)]
async fn action_log_channel(ctx: PoiseContext<'_>, channel: Option<Channel>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    if let Err(e) = persistence::set_guild_log_channel(
        &ctx.data().database,
        guild_id,
        channel.clone().map(|x| x.id().get() as i64),
    )
    .await
    {
        return Err(e.into());
    }

    if let Some(channel) = channel {
        let _ = send_ephemeral_reply(
            &ctx,
            format!("Guild action log channel has been set to {}", channel),
        )
        .await;
    } else {
        let _ = send_ephemeral_reply(
            &ctx,
            "Guild action log channel has been removed.".to_string(),
        )
        .await;
    }

    log_action(&ActionType::GuildSetup,
               LogActionArguments::triggered_by_user(&ctx),
               "The action log channel has been set to this lovely place here. I recommend muting this channel, lul.").await?;

    Ok(())
}

/// Set a default role for new server members. Leave the role empty to stop setting default roles.
#[poise::command(slash_command)]
async fn default_role(ctx: PoiseContext<'_>, role: Option<Role>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    if role
        .as_ref()
        .is_some_and(permissions::does_role_have_dangerous_permissions)
    {
        return Err(ValidationError::new(
            "That role has moderation or admin permissions, so it can't be handed out automatically.",
        )
        .into());
    }

    if let Err(e) = persistence::set_guild_default_role(
        &ctx.data().database,
        guild_id,
        role.clone().map(|x| x.id.get() as i64),
    )
    .await
    {
        return Err(e.into());
    }

    if let Some(role) = role {
        let message = format!("Guild default role has been set to {}", role);
        let _ = send_ephemeral_reply(&ctx, &message).await;
        let _ = log_action(
            &ActionType::GuildSetup,
            LogActionArguments::triggered_by_user(&ctx),
            message,
        )
        .await;
    } else {
        let message = "Guild default role has been removed.";
        let _ = send_ephemeral_reply(&ctx, message).await;
        let _ = log_action(
            &ActionType::GuildSetup,
            LogActionArguments::triggered_by_user(&ctx),
            message,
        )
        .await;
    }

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
    validate_user_input(&name, MAX_CURRENCY_NAME_LENGTH)?;

    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    if let Err(e) =
        persistence::create_currency(&ctx.data().database, guild_id, &name, emoji.to_string()).await
    {
        return Err(e.into());
    }

    let message = format!("Created currency **{emoji} {name}**");
    let _ = send_ephemeral_reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await?;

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
    validate_user_input(&new_name, MAX_CURRENCY_NAME_LENGTH)?;

    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let currency = persistence::get_currency(&ctx.data().database, guild_id, &currency).await?;

    if let Err(e) = persistence::update_currency(
        &ctx.data().database,
        currency.id,
        &new_name,
        new_emoji.to_string(),
    )
    .await
    {
        return Err(e.into());
    }

    let message = format!(
        "Renamed currency {}{} to **{new_emoji}{new_name}**",
        currency.emoji, currency.name
    );
    let _ = send_ephemeral_reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await?;

    Ok(())
}

/// Delete a currency. THIS CANNOT BE UNDONE.
#[poise::command(slash_command)]
pub async fn delete(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let currency = persistence::get_currency(&ctx.data().database, guild_id, &currency).await?;

    let default_currency =
        persistence::get_guild_default_currency(&ctx.data().database, guild_id).await?;

    if currency.id == default_currency.id {
        return Err("Cannot delete the default currency of this server.".into());
    }

    let (characters, wallets) =
        persistence::get_all_currency_owners(&ctx.data().database, currency.id).await?;
    if !characters.is_empty() || !wallets.is_empty() {
        let mut result =
            String::from("Cannot delete currency, as it is still being held by the following:\n");

        if !characters.is_empty() {
            result.push_str("### Characters:\n");
            for (name, amount) in characters {
                result.push_str(&format!("- {name} : {amount}\n"));
            }
            result.push('\n');
        }

        if !wallets.is_empty() {
            result.push_str("### Wallets:\n");
            for (name, amount) in wallets {
                result.push_str(&format!("- {name} : {amount}\n"));
            }
        }

        return Err(result.into());
    }

    if let Err(e) = persistence::delete_currency(&ctx.data().database, currency.id).await {
        return Err(e.into());
    }

    let message = format!("Deleted currency {}{}.", currency.emoji, currency.name);
    let _ = send_ephemeral_reply(&ctx, &message).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await?;

    Ok(())
}
