use std::sync::Arc;
use std::sync::atomic::Ordering;

use chrono::{Datelike, Duration, NaiveDate, Utc, Weekday};
use serenity::prelude::Context;
use sqlx::{Pool, Sqlite};

use crate::events::send_error_to_log_channel;
use crate::shared::data::Data;
use crate::shared::shared_actions;

pub async fn start_weekly_reset_thread(ctx: &Context, data: &Data) {
    let ctx = Arc::new(ctx.clone());
    if !data.is_weekly_reset_thread_running.load(Ordering::Relaxed) {
        let ctx_in_thread = Arc::clone(&ctx);
        let database = data.database.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(calculate_duration_until_next_run()).await;
                execute_weekly_reset(Arc::clone(&ctx_in_thread), database.clone()).await;
            }
        });

        data.is_weekly_reset_thread_running
            .swap(true, Ordering::Relaxed);
    }
}

fn calculate_duration_until_next_run() -> std::time::Duration {
    let now = Utc::now();
    let now_iso = now.iso_week();

    let last_monday = NaiveDate::from_isoywd_opt(now_iso.year(), now_iso.week(), Weekday::Mon)
        .expect("Week 1 Monday should always exist, even if it's within the last year.");

    let next_run = (last_monday + Duration::days(7))
        .and_hms_opt(0, 1, 0)
        .expect("Should never return None when passing 0's.");
    let seconds_until_next_run = next_run
        .signed_duration_since(now.naive_utc())
        .num_seconds()
        .unsigned_abs();

    std::time::Duration::from_secs(seconds_until_next_run)
}

async fn execute_weekly_reset(ctx: Arc<Context>, database: Pool<Sqlite>) {
    if let Err(error) = shared_actions::execute_weekly_reset(&ctx, &database).await {
        send_error_to_log_channel(&ctx, error).await;
    }
}
