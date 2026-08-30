use crate::commands::autocompletion::autocomplete_dataset_name;
use crate::commands::character_commands::validate_user_input;
use crate::commands::{Error, ensure_guild_exists, send_ephemeral_reply};
use crate::shared::action_log::{ActionType, LogActionArguments, log_action};
use crate::shared::errors::{CommandInvocationError, ParseError};
use crate::shared::{PoiseContext, persistence};
use serenity::all::{Mention, Role, RoleId};
use serenity::model::channel::Channel;

/// Configure this server.
#[poise::command(
    prefix_command,
    slash_command,
    guild_only,
    subcommands("dataset", "name", "first_setup"),
    subcommand_required,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn setup_guild(_: PoiseContext<'_>) -> Result<(), Error> {
    Ok(())
}

/// Set which dataset should be used. Only datasets of servers in which you got a character are shown.
#[poise::command(prefix_command, slash_command)]
async fn dataset(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_dataset_name"]
    #[description = "The name of the dataset."]
    dataset_name: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await;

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
        let _ = send_ephemeral_reply(&ctx, "Something went wrong. Whoopsie!").await;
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
#[poise::command(prefix_command, slash_command)]
async fn name(ctx: PoiseContext<'_>, name: String) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await;

    if let Err(e) = persistence::set_guild_name(&ctx.data().database, guild_id, name.clone()).await
    {
        let _ = send_ephemeral_reply(&ctx, "Something went wrong. Whoopsie.").await;
        return Err(e.into());
    }

    let _ = send_ephemeral_reply(&ctx, format!("Guild name has been set to {}", name)).await;
    log_action(
        &ActionType::Initialization,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Guild Name has been set to **{name}**"),
    )
    .await?;

    Ok(())
}

/// Set everything at once, or leave things empty to not set them. Too lazy to split this up currently.
#[poise::command(prefix_command, slash_command)]
pub async fn first_setup(
    ctx: PoiseContext<'_>,
    name: Option<String>,
    action_log_channel: Option<Channel>,
    default_member_role: Option<Role>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;

    let name = if let Some(name) = name {
        validate_user_input(&name)?;
        Some(name)
    } else {
        None
    };
    let action_log_channel_id = action_log_channel.map(|x| x.id().get() as i64);
    let default_member_role_id = default_member_role.map(|x| x.id.get() as i64);

    match sqlx::query!(
        "INSERT INTO guild (id, name, action_log_channel_id, default_member_role_id) VALUES (?, ?, ?, ?)
ON CONFLICT (id) DO UPDATE SET
    name = excluded.name,
    action_log_channel_id = excluded.action_log_channel_id,
    default_member_role_id = excluded.default_member_role_id
RETURNING *",
        guild_id,
        name,
        action_log_channel_id,
        default_member_role_id
    )
        .fetch_one(&ctx.data().database)
        .await {
        Ok(record) => {
            send_ephemeral_reply(&ctx, "Guild has been successfully set up!").await?;
            log_action(&ActionType::Initialization,
                       LogActionArguments::triggered_by_user(&ctx),
                       "The action log channel has been set to this lovely place here. I recommend muting this channel, lul.").await?;
            if let Some(name) = record.name {
                log_action(
                    &ActionType::Initialization,
                    LogActionArguments::triggered_by_user(&ctx),
                    format!("Guild Name has been set to **{name}**"),
                )
                    .await?;
            }
            if let Some(default_member_role_id) = record.default_member_role_id {
                let role = RoleId::new(default_member_role_id as u64);
                let mention = Mention::Role(role);
                log_action(
                    &ActionType::Initialization,
                    LogActionArguments::triggered_by_user(&ctx),
                    format!("Default Member Role has been set to **{mention}**"),
                )
                    .await?;
            }

            Ok(())
        }
        Err(e) => {
            Err(Box::new(CommandInvocationError::new(format!("Something went wrong! {}", e))))
        }
    }
}
