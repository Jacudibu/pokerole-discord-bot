//! Resets the monthly limits on the first of each month.

use crate::character_post::update_character_post_in_background;
use crate::data::Data;
use crate::error_log::send_error_to_log_channel;
use backend::character::terastallization::reset_terastallization_charges;
use backend::guild::action_log_channel_ids;
use backend::schedule::next_monthly_reset;
use chrono::Utc;
use game_data::MultiSourceGameData;
use serenity::all::Context;
use sqlx::{Pool, Sqlite};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const ANNOUNCEMENT: &str =
    "📅 [System] Performing monthly reset.\n- Terastallization Charges have been reset.";

pub fn start(ctx: &Context, data: &Data) {
    if data
        .is_monthly_reset_thread_running
        .swap(true, Ordering::Relaxed)
    {
        return;
    }

    let ctx = ctx.clone();
    let database = data.database.clone();
    let game = Arc::clone(&data.game);
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let wait = (next_monthly_reset(now) - now).to_std().unwrap_or_default();
            tokio::time::sleep(wait).await;

            // Each reset runs as its own task, so a panic in one doesn't end the schedule.
            let (ctx, database, game) = (ctx.clone(), database.clone(), Arc::clone(&game));
            let reset = tokio::spawn(async move { execute(&ctx, &database, &game).await });
            if let Err(e) = reset.await {
                log::error!("The monthly reset failed: {e}");
            }
        }
    });
}

async fn execute(ctx: &Context, database: &Pool<Sqlite>, game: &MultiSourceGameData) {
    let character_ids = match reset_terastallization_charges(database).await {
        Ok(character_ids) => character_ids,
        Err(e) => {
            send_error_to_log_channel(ctx, e.to_string()).await;
            return;
        }
    };

    match action_log_channel_ids(database).await {
        Ok(channel_ids) => super::announce(ctx, channel_ids, ANNOUNCEMENT).await,
        Err(e) => send_error_to_log_channel(ctx, e.to_string()).await,
    }

    for character_id in character_ids {
        update_character_post_in_background(ctx, database, game, character_id).await;
    }
}
