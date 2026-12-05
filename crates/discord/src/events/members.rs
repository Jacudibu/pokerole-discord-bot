//! Gives new members the default role and keeps the cached names up to date.

use backend::guild::{action_log_channel_id, default_member_role_id};
use pokerole_discord_bot::{Data, Error};
use serenity::all::{ChannelId, Context, CreateMessage, GuildId, Member, RoleId};
use sqlx::{Pool, Sqlite};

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
        // Servers without a default role skip the name update as well.
        Ok(None) => return Ok(()),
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

/// Failures are ignored, as there is nowhere else to report them.
async fn send_to_action_log(
    ctx: &Context,
    database: &Pool<Sqlite>,
    guild_id: GuildId,
    message: String,
) {
    let Ok(Some(channel_id)) = action_log_channel_id(database, guild_id.get() as i64).await else {
        return;
    };
    let _ = ChannelId::new(channel_id as u64)
        .send_message(ctx, CreateMessage::new().content(message))
        .await;
}
