//! Resets the weekly limits every Monday and tells the servers about it.

use crate::error_log::send_error_to_log_channel;
use backend::character::spar::reset_weekly_spar_counts;
use backend::guild::action_log_channel_ids;
use backend::schedule::next_weekly_reset;
use chrono::Utc;
use pokerole_discord_bot::Data;
use serenity::all::Context;
use sqlx::{Pool, Sqlite};
use std::sync::atomic::Ordering;

const ANNOUNCEMENT: &str =
    "📅 [System] Performing weekly reset.\n- Weekly Spar counts have been reset.";

pub fn start(ctx: &Context, data: &Data) {
    if data
        .is_weekly_reset_thread_running
        .swap(true, Ordering::Relaxed)
    {
        return;
    }

    let ctx = ctx.clone();
    let database = data.database.clone();
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let wait = (next_weekly_reset(now) - now).to_std().unwrap_or_default();
            tokio::time::sleep(wait).await;

            if let Err(e) = execute(&ctx, &database).await {
                send_error_to_log_channel(&ctx, e.to_string()).await;
            }
        }
    });
}

/// Also used by `/admin_intervention`.
pub async fn execute(ctx: &Context, database: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
    reset_weekly_spar_counts(database).await?;
    // Updating character posts is disabled until we figure out how to reopen forum threads without sending a message...
    let channel_ids = action_log_channel_ids(database).await?;
    super::announce(ctx, channel_ids, ANNOUNCEMENT).await;
    Ok(())
}
