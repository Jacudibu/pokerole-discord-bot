//! What `/delete_character` and `/sacrifice_character` have in common.

use super::wallet_post::update_wallet_post;
use crate::constants::DISCORD_MESSAGE_LENGTH_LIMIT;
use crate::error_handling::handle_error_during_message_edit;
use crate::quest_post::update_quest_message;
use crate::{Error, PoiseContext};
use backend::character::deletion::{DeletedCharacter, DeletionError};
use backend::errors::CommandInvocationError;
use serenity::all::{ChannelId, EditMessage, EditThread, MessageId};

const DELETED_MARKER: &str = "**[DELETED]**\n";

/// Brings the posts which showed the character up to date. The character is gone already,
/// so failures don't fail the command.
pub async fn update_posts_after_deletion(ctx: &PoiseContext<'_>, deleted: &DeletedCharacter) {
    ctx.data()
        .cache
        .update_character_names(&ctx.data().database)
        .await;

    for wallet_id in &deleted.wallet_ids {
        update_wallet_post(ctx, *wallet_id).await;
    }
    for quest_id in &deleted.open_quest_ids {
        if let Err(e) = update_quest_message(ctx.serenity_context(), ctx.data(), *quest_id).await {
            log::warn!("Failed to update the post of quest {quest_id}: {e}");
        }
    }

    // Last, as any other message in the thread would bring it back from the archive.
    mark_character_post_as_deleted(ctx, deleted).await;
}

async fn mark_character_post_as_deleted(ctx: &PoiseContext<'_>, deleted: &DeletedCharacter) {
    let context = ctx.serenity_context();
    let channel_id = ChannelId::from(deleted.post_channel_id as u64);
    let message = context
        .http
        .get_message(channel_id, MessageId::from(deleted.post_message_id as u64))
        .await;
    if let Ok(mut message) = message {
        let content = render_deleted_post(&message.content);
        if let Err(e) = message
            .edit(
                context,
                EditMessage::new().content(&content).components(Vec::new()),
            )
            .await
        {
            // Also takes care of threads which are archived already.
            handle_error_during_message_edit(
                context,
                e,
                message,
                content,
                Some(Vec::new()),
                &deleted.name,
                Some(ctx.channel_id()),
            )
            .await;
        }
    }

    // Archiving is optional, the character is gone either way.
    let _ = channel_id
        .edit_thread(context, EditThread::new().archived(true))
        .await;
}

fn render_deleted_post(content: &str) -> String {
    DELETED_MARKER
        .chars()
        .chain(content.chars())
        .take(DISCORD_MESSAGE_LENGTH_LIMIT)
        .collect()
}

/// Warns about wallets which are about to lose their only owner. Empty if there are none.
pub fn render_abandoned_wallets_warning(wallet_names: &[String]) -> String {
    match wallet_names {
        [] => String::new(),
        [name] => format!("\n⚠️ The wallet {name} will be left without an owner."),
        names => format!(
            "\n⚠️ These wallets will be left without an owner: {}.",
            names.join(", ")
        ),
    }
}

/// Points out wallets which have lost their only owner. Empty if there are none.
pub fn render_abandoned_wallets(wallet_names: &[String]) -> String {
    match wallet_names {
        [] => String::new(),
        [name] => format!(
            "\nThe wallet {name} has no owner anymore. An admin can add one with `/add_wallet_owner`."
        ),
        names => format!(
            "\nThese wallets have no owner anymore: {}. An admin can add one with `/add_wallet_owner`.",
            names.join(", ")
        ),
    }
}

pub fn render_deletion_error(error: &DeletionError) -> &'static str {
    match error {
        DeletionError::CharacterNotFound => "That character doesn't exist anymore!",
        DeletionError::NotRetired => {
            "Only retired characters can be deleted. Use `/retire_character` first!"
        }
        DeletionError::AlreadyRetired => "Retired characters can't be sacrificed!",
        DeletionError::NotYourCharacter => "That's not your character!",
        DeletionError::ExperienceChanged => {
            "Your character's experience has changed in the meantime, please try again!"
        }
        DeletionError::UserNotFound { .. } | DeletionError::Database(_) => {
            "Something went wrong, nothing has been deleted. Please try again!"
        }
    }
}

/// Turns a failed quote into what the global error handler shows to the user.
/// Only unexpected failures are logged, the rest are the user's mistakes.
pub fn quote_error(error: DeletionError) -> Error {
    let result = CommandInvocationError::new(render_deletion_error(&error));
    match error {
        DeletionError::UserNotFound { .. } | DeletionError::Database(_) => {
            result.should_be_logged().into()
        }
        _ => result.into(),
    }
}

/// For errors after the confirmation, which don't reach the global error handler.
pub fn log_if_unexpected(error: &DeletionError, character_id: i64) {
    if let DeletionError::UserNotFound { .. } | DeletionError::Database(_) = error {
        log::error!("Deleting character {character_id} failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleted_post_keeps_its_content() {
        assert_eq!("**[DELETED]**\n## Ash", render_deleted_post("## Ash"));
    }

    #[test]
    fn deleted_post_stays_within_the_message_limit() {
        let result = render_deleted_post(&"é".repeat(DISCORD_MESSAGE_LENGTH_LIMIT));

        assert_eq!(DISCORD_MESSAGE_LENGTH_LIMIT, result.chars().count());
    }

    #[test]
    fn abandoned_wallets_are_only_mentioned_if_there_are_any() {
        assert_eq!("", render_abandoned_wallets(&[]));
        assert_eq!("", render_abandoned_wallets_warning(&[]));
        assert_eq!(
            "\nThe wallet Team has no owner anymore. An admin can add one with `/add_wallet_owner`.",
            render_abandoned_wallets(&["Team".into()])
        );
        assert_eq!(
            "\n⚠️ These wallets will be left without an owner: Shop, Team.",
            render_abandoned_wallets_warning(&["Shop".into(), "Team".into()])
        );
    }
}
