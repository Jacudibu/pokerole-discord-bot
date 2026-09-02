use std::sync::Arc;
use std::sync::atomic::Ordering;

use serenity::all::OnlineStatus;
use serenity::gateway::ActivityData;
use serenity::prelude::Context;
use sqlx::{Pool, Sqlite};

use crate::shared::data::Data;
use crate::shared::persistence;

pub async fn start_status_updater_thread(ctx: &Context, data: &Data) {
    let ctx = Arc::new(ctx.clone());
    if !data.is_status_update_thread_running.load(Ordering::Relaxed) {
        let ctx_in_thread = Arc::clone(&ctx);
        let database = data.database.clone();
        tokio::spawn(async move {
            let mut iteration = 0;
            loop {
                update_status_message(Arc::clone(&ctx_in_thread), database.clone(), iteration)
                    .await;

                let sleep_time = match iteration {
                    0 => 16,  // Restart status is just for fun and doesn't need to last long
                    _ => 182, // 3-minute-ish wait times
                };

                tokio::time::sleep(std::time::Duration::from_secs(sleep_time)).await;
                iteration += 1;
            }
        });

        data.is_status_update_thread_running
            .swap(true, Ordering::Relaxed);
    }
}

async fn update_status_message(ctx: Arc<Context>, database: Pool<Sqlite>, iteration: u64) {
    let message = if iteration == 0 {
        Some("Just restarted!".to_string())
    } else if iteration.is_multiple_of(100) {
        Some("Plotting world domination".to_string())
    } else {
        match iteration % 2 {
            0 => server_count(database).await,
            1 => character_count(database).await,
            _ => character_count(database).await,
        }
    };

    if let Some(message) = message {
        ctx.set_presence(Some(ActivityData::custom(message)), OnlineStatus::Online);
    }
}

async fn character_count(database: Pool<Sqlite>) -> Option<String> {
    let Ok(count) = persistence::get_total_character_count(&database, None).await else {
        return None;
    };

    Some(format!("Watching over {count} characters!"))
}

async fn server_count(database: Pool<Sqlite>) -> Option<String> {
    let Ok(count) = persistence::get_total_guild_count(&database).await else {
        return None;
    };

    Some(format!("Active on {count} servers!"))
}
