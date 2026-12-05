//! Resets the monthly limits on the first of each month.

use crate::character_post::update_character_post_with_game_data;
use crate::error_log::send_error_to_log_channel;
use backend::character::terastallization::reset_terastallization_charges;
use backend::guild::action_log_channel_ids;
use backend::schedule::next_monthly_reset;
use chrono::Utc;
use game_data::GameData;
use pokerole_discord_bot::Data;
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
    let game_data = Arc::clone(&data.game.base_data);
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let wait = (next_monthly_reset(now) - now).to_std().unwrap_or_default();
            tokio::time::sleep(wait).await;

            execute(&ctx, &database, &game_data).await;
        }
    });
}

async fn execute(ctx: &Context, database: &Pool<Sqlite>, game_data: &GameData) {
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
        update_character_post_with_game_data(ctx, database, game_data, character_id).await;
    }
}
