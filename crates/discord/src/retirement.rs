//! Retires a character and brings Discord up to date. Used by `/retire_character` and when a member leaves.

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::character_post::update_character_post_with_serenity_context;
use backend::character::CharacterRef;
use backend::character::retirement::retire_character;
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Data, Error};
use serenity::all::{ChannelId, Context, EditThread, UserId};
use tokio::join;

/// Returns the message describing what happened.
pub async fn retire(
    ctx: &Context,
    data: &Data,
    log_action_arguments: LogActionArguments<'_>,
    character: &CharacterRef,
    owner_id: UserId,
) -> Result<String, Error> {
    let stat_channel_id = retire_character(&data.database, character.id)
        .await
        .map_err(|e| {
            CommandInvocationError::new(format!(
                "Something went wrong when trying to retire {}:\n```{e:?}```",
                character.name
            ))
            .should_be_logged()
        })?;
    let message = format!("{} has been retired.", character.name);

    let update_names = data.cache.update_character_names(&data.database);
    let update_post = update_character_post_with_serenity_context(
        ctx,
        log_action_arguments.guild_id,
        log_action_arguments.channel_id,
        owner_id,
        data,
        character.id,
    );
    let log = log_action(
        &ActionType::CharacterRetirement,
        log_action_arguments,
        &message,
    );
    join!(log, update_names, update_post);

    // Archiving is optional, the character is retired either way.
    let _ = ChannelId::new(stat_channel_id as u64)
        .edit_thread(ctx, EditThread::new().archived(true))
        .await;
    Ok(message)
}
