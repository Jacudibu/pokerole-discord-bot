use std::sync::Arc;
use std::sync::atomic::Ordering;

use serenity::all::OnlineStatus;
use serenity::gateway::ActivityData;
use serenity::prelude::Context;
use sqlx::{Pool, Sqlite};

use crate::shared::data::Data;

pub async fn start_status_updater_thread(ctx: &Context, data: &Data) {
    let ctx = Arc::new(ctx.clone());
    if !data.is_status_update_thread_running.load(Ordering::Relaxed) {
        let ctx_in_thread = Arc::clone(&ctx);
        let database = data.database.clone();
        tokio::spawn(async move {
            loop {
                update_status_message(Arc::clone(&ctx_in_thread), database.clone()).await;
                tokio::time::sleep(std::time::Duration::from_secs(181)).await;
            }
        });

        data.is_status_update_thread_running
            .swap(true, Ordering::Relaxed);
    }
}

async fn update_status_message(ctx: Arc<Context>, database: Pool<Sqlite>) {
    let character_count =
        sqlx::query!("SELECT COUNT(*) as count FROM character WHERE is_retired = false")
            .fetch_one(&database)
            .await
            .unwrap()
            .count;

    ctx.set_presence(
        Some(ActivityData::custom(format!(
            "Watching over {character_count} characters!"
        ))),
        OnlineStatus::Online,
    );
}
