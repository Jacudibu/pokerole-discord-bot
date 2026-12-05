//! Reacting with a cross mark deletes a reply of the bot, if you ran the command behind it.

use pokerole_discord_bot::Error;
use serenity::all::{Context, MessageInteractionMetadata, Reaction, ReactionType};

const CROSS_MARK: &str = "❌";
const CROSS_MARK_BUTTON: &str = "❎";

pub async fn handle_reaction_add(ctx: &Context, reaction: &Reaction) -> Result<(), Error> {
    if is_delete_request(&reaction.emoji) {
        delete_bot_message(ctx, reaction).await?;
    }
    Ok(())
}

fn is_delete_request(emoji: &ReactionType) -> bool {
    let name = match emoji {
        ReactionType::Custom { name, .. } => name.as_deref(),
        ReactionType::Unicode(value) => Some(value.as_str()),
        _ => None,
    };
    matches!(name, Some(CROSS_MARK | CROSS_MARK_BUTTON))
}

async fn delete_bot_message(ctx: &Context, reaction: &Reaction) -> Result<(), Error> {
    let Some(user_id) = reaction.user_id else {
        return Ok(());
    };
    let message = reaction.message(ctx).await?;
    if !message.author.bot || ctx.cache.current_user().id != message.author.id {
        return Ok(());
    }
    let Some(metadata) = message.interaction_metadata else {
        return Ok(());
    };
    let MessageInteractionMetadata::Command(command) = *metadata else {
        log::info!(
            "Encountered invalid message interaction metadata when trying to delete a message!"
        );
        return Ok(());
    };

    if command.user.id == user_id {
        ctx.http
            .delete_message(
                reaction.channel_id,
                reaction.message_id,
                Some("Delete emoji was sent."),
            )
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cross_marks_request_deletion() {
        let unicode = |value: &str| ReactionType::Unicode(value.to_string());

        assert!(is_delete_request(&unicode("❌")));
        assert!(is_delete_request(&unicode("❎")));
        assert!(!is_delete_request(&unicode("✅")));
    }
}
