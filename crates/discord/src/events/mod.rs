//! Gateway events and background jobs which have been moved out of the old code.

mod backups;
mod monthly_reset;
mod restart_notification;
pub mod weekly_reset;

use pokerole_discord_bot::Data;
use serenity::all::{ChannelId, Context, CreateMessage};

/// Starts the jobs. `Ready` can be received more than once, so each of them must only start once.
/// The restart notification is sent every time.
pub fn on_ready(ctx: &Context, data: &Data) {
    backups::start(ctx, data);
    weekly_reset::start(ctx, data);
    monthly_reset::start(ctx, data);
    restart_notification::send(ctx, data);
}

/// Posts a message to each of the channels. Channels which can't be posted to are skipped.
async fn announce(ctx: &Context, channel_ids: Vec<i64>, message: &str) {
    for channel_id in channel_ids {
        let _ = ChannelId::new(channel_id as u64)
            .send_message(ctx, CreateMessage::new().content(message))
            .await;
    }
}
