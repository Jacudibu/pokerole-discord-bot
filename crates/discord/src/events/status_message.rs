//! Rotates the status message of the bot.

use backend::guild::{active_character_count, guild_count};
use pokerole_discord_bot::Data;
use serenity::all::{ActivityData, Context, OnlineStatus};
use sqlx::{Pool, Sqlite};
use std::sync::atomic::Ordering;
use std::time::Duration;

pub fn start(ctx: &Context, data: &Data) {
    if data
        .is_status_update_thread_running
        .swap(true, Ordering::Relaxed)
    {
        return;
    }

    let ctx = ctx.clone();
    let database = data.database.clone();
    tokio::spawn(async move {
        let mut iteration = 0;
        loop {
            if let Some(message) = message(&database, iteration).await {
                ctx.set_presence(Some(ActivityData::custom(message)), OnlineStatus::Online);
            }

            // The restart status is just for fun and doesn't need to last long.
            let seconds = if iteration == 0 { 16 } else { 182 };
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            iteration += 1;
        }
    });
}

/// `None` keeps the current status.
async fn message(database: &Pool<Sqlite>, iteration: u64) -> Option<String> {
    if iteration == 0 {
        Some("Just restarted!".to_string())
    } else if iteration.is_multiple_of(100) {
        Some("Plotting world domination".to_string())
    } else if iteration.is_multiple_of(2) {
        let count = guild_count(database).await.ok()?;
        Some(format!("Active on {count} servers!"))
    } else {
        let count = active_character_count(database).await.ok()?;
        Some(format!("Watching over {count} characters!"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn messages_rotate(db: Pool<Sqlite>) {
        for (iteration, expected) in [
            (0, "Just restarted!"),
            (1, "Watching over 0 characters!"),
            (2, "Active on 0 servers!"),
            (100, "Plotting world domination"),
        ] {
            assert_eq!(Some(expected.to_string()), message(&db, iteration).await);
        }
    }
}
