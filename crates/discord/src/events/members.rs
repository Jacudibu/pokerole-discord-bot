//! Gives new members the default role and keeps the cached names up to date.

use crate::Error;
use crate::action_log_message::send_to_action_log;
use crate::data::Data;
use backend::guild::default_member_role_id;
use serenity::all::{Context, Member, RoleId};

pub async fn handle_addition(ctx: &Context, data: &Data, member: &Member) -> Result<(), Error> {
    let guild_id = member.guild_id.get() as i64;
    match default_member_role_id(&data.database, guild_id).await {
        Ok(Some(role_id)) => {
            if let Err(e) = member.add_role(ctx, RoleId::new(role_id as u64)).await {
                send_to_action_log(
                    ctx,
                    &data.database,
                    member.guild_id,
                    format!("Failed setting default role for new user: {e}"),
                )
                .await;
            }
        }
        Ok(None) => {}
        Err(e) => log::warn!("Failed to load the default role of guild {guild_id}: {e}"),
    }

    update_name(data, member).await;
    Ok(())
}

/// Remembers the name shown for a member, which is used by the autocompletion.
pub async fn update_name(data: &Data, member: &Member) {
    let name = member.nick.as_ref().unwrap_or(&member.user.name).clone();
    data.cache
        .update_or_add_user_name(&member.guild_id, &member.user.id, name, &data.database)
        .await;
}
