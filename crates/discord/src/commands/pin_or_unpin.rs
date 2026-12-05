//! The "Pin or Unpin" message context menu entry.

use backend::errors::CommandInvocationError;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::Message;

/// Pin or Unpin a message
#[poise::command(context_menu_command = "Pin or Unpin")]
pub async fn pin_or_unpin(
    ctx: PoiseContext<'_>,
    #[description = "Message which should be (un)pinned."] message: Message,
) -> Result<(), Error> {
    let audit_log = format!(
        "Requested by {} (ID: {})",
        ctx.author().name,
        ctx.author().id
    );
    let action = PinAction::for_message(message.pinned);

    let result = match action {
        PinAction::Pin => {
            ctx.http()
                .pin_message(message.channel_id, message.id, Some(&audit_log))
                .await
        }
        PinAction::Unpin => {
            ctx.http()
                .unpin_message(message.channel_id, message.id, Some(&audit_log))
                .await
        }
    };
    result.map_err(|e| CommandInvocationError::new(action.render_failure(&e.to_string())))?;

    ctx.send(
        CreateReply::default()
            .content(action.render_success())
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PinAction {
    Pin,
    Unpin,
}

impl PinAction {
    /// Messages are toggled.
    fn for_message(is_pinned: bool) -> Self {
        if is_pinned { Self::Unpin } else { Self::Pin }
    }

    fn render_success(self) -> &'static str {
        match self {
            Self::Pin => "Message has been pinned!",
            Self::Unpin => "Message has been unpinned!",
        }
    }

    fn render_failure(self, reason: &str) -> String {
        let verb = match self {
            Self::Pin => "pin",
            Self::Unpin => "unpin",
        };
        format!("Failed to {verb} message.\n```{reason}```")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_messages_get_unpinned_and_the_other_way_around() {
        assert_eq!(PinAction::Unpin, PinAction::for_message(true));
        assert_eq!(PinAction::Pin, PinAction::for_message(false));
    }

    #[test]
    fn failure_names_the_action_and_reason() {
        assert_eq!(
            "Failed to unpin message.\n```Missing Permissions```",
            PinAction::Unpin.render_failure("Missing Permissions")
        );
    }
}
