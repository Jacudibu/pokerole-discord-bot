//! The buttons below `/create_role_reaction_post` which add or remove a role.
//!
//! The custom id format (`toggle-role_123`) must stay stable for old posts to keep working.

use crate::action_log_message::send_to_action_log;
use crate::role_permissions::does_role_have_dangerous_permissions;
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Data, Error};
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateInteractionResponse,
    CreateInteractionResponseMessage, RoleId,
};

const CUSTOM_ID_PREFIX: &str = "toggle-role_";

pub fn custom_id(role_id: RoleId) -> String {
    format!("{CUSTOM_ID_PREFIX}{role_id}")
}

pub fn is_toggle_role(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && interaction.data.custom_id.starts_with(CUSTOM_ID_PREFIX)
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let (Some(guild_id), Some(member)) = (interaction.guild_id, &interaction.member) else {
        return Ok(());
    };
    let custom_id = &interaction.data.custom_id;
    let role_id = parse_custom_id(custom_id).ok_or_else(|| {
        CommandInvocationError::new(format!("Invalid role button: {custom_id}")).should_be_logged()
    })?;
    let role = ctx.http.get_guild_role(guild_id, role_id).await?;

    if does_role_have_dangerous_permissions(&role) {
        return Err(CommandInvocationError::new(format!(
            "Someone tried assigning themselves a role with dangerous permissions: {role_id}"
        ))
        .should_be_logged()
        .into());
    }

    let result = if member.roles.contains(&role_id) {
        member
            .remove_role(ctx, &role)
            .await
            .map(|()| format!("Removed the role {role}."))
            .map_err(|e| format!("Failed to remove the role {role}: {e}"))
    } else {
        member
            .add_role(ctx, &role)
            .await
            .map(|()| format!("Assigned the role {role}."))
            .map_err(|e| format!("Failed to add the role {role}: {e}"))
    };

    let content = match &result {
        Ok(message) | Err(message) => message,
    };
    let reply = CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .content(content);
    let _ = interaction
        .create_response(ctx, CreateInteractionResponse::Message(reply))
        .await;

    if let Err(error) = result {
        send_to_action_log(ctx, &data.database, guild_id, error).await;
    }
    Ok(())
}

fn parse_custom_id(custom_id: &str) -> Option<RoleId> {
    let id: u64 = custom_id.strip_prefix(CUSTOM_ID_PREFIX)?.parse().ok()?;
    // Ids can't be zero, serenity panics on those.
    (id != 0).then(|| RoleId::new(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_id_format_is_stable() {
        assert_eq!("toggle-role_123", custom_id(RoleId::new(123)));
        assert_eq!(Some(RoleId::new(123)), parse_custom_id("toggle-role_123"));
    }

    #[test]
    fn broken_custom_ids_are_rejected() {
        assert_eq!(None, parse_custom_id("toggle-role_"));
        assert_eq!(None, parse_custom_id("toggle-role_0"));
        assert_eq!(None, parse_custom_id("toggle-role_abc"));
    }
}
