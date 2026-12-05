//! Plain messages in a server's action log channel, for problems nobody else would see.

use backend::guild::action_log_channel_id;
use serenity::all::{ChannelId, Context, CreateMessage, GuildId};
use sqlx::{Pool, Sqlite};

/// Failures are ignored, as there is nowhere else to report them.
pub async fn send_to_action_log(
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
