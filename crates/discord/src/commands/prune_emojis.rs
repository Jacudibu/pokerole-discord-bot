//! `/prune_emojis`

use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::emoji::remove_deleted_emojis;
use poise::CreateReply;

/// Removes emoji which have been manually deleted from the server from the database.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn prune_emojis(ctx: PoiseContext<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only!");
    let existing: Vec<String> = ctx
        .serenity_context()
        .http
        .get_emojis(guild_id)
        .await?
        .iter()
        .map(ToString::to_string)
        .collect();

    let removed =
        remove_deleted_emojis(&ctx.data().database, guild_id.get() as i64, &existing).await?;

    for text in split_long_messages(render(&removed)) {
        ctx.send(CreateReply::default().content(text).ephemeral(true))
            .await?;
    }
    Ok(())
}

fn render(removed: &[String]) -> String {
    if removed.is_empty() {
        return "Didn't find any deleted emojis!".to_string();
    }

    format!(
        "Removed {} emojis.\n```{}```",
        removed.len(),
        removed.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_removed_emojis() {
        let removed = ["<:a:1>".to_string(), "<:b:2>".to_string()];

        assert_eq!("Removed 2 emojis.\n```<:a:1>\n<:b:2>```", render(&removed));
        assert_eq!("Didn't find any deleted emojis!", render(&[]));
    }
}
