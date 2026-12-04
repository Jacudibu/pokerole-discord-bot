//! The bot's own error log channel.

use pokerole_discord_bot::ERROR_LOG_CHANNEL;
use serenity::all::{Context, CreateMessage};

pub async fn send_error_to_log_channel(ctx: &Context, message: impl Into<String>) {
    let _ = ERROR_LOG_CHANNEL
        .send_message(ctx, CreateMessage::new().content(message))
        .await;
}
