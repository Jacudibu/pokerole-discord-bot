use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use chrono::{Duration, Utc};
use serenity::all::{CreateAttachment, CreateMessage};
use serenity::model::id::ChannelId;
use serenity::prelude::Context;
use sqlx::{Pool, Sqlite};

use crate::events::send_error_to_log_channel;
use crate::shared::data::Data;

pub async fn start_backup_thread(ctx: &Context, data: &Data) {
    if let Ok(backup_channel_id) = std::env::var("DB_BACKUP_CHANNEL_ID") {
        if let Ok(backup_channel_id) = backup_channel_id.parse() {
            let ctx = Arc::new(ctx.clone());
            if !data.is_backup_thread_running.load(Ordering::Relaxed) {
                let ctx_in_thread = Arc::clone(&ctx);
                let database = data.database.clone();
                tokio::spawn(async move {
                    loop {
                        upload_backup(Arc::clone(&ctx_in_thread), &database, backup_channel_id)
                            .await;
                        tokio::time::sleep(calculate_duration_until_next_run()).await;
                    }
                });

                data.is_backup_thread_running.swap(true, Ordering::Relaxed);
            }
        } else {
            log::error!("Unable to parse DB_BACKUP_CHANNEL_ID into u64.")
        }
    } else {
        log::info!("Skipping database backups: DB_BACKUP_CHANNEL_ID is not defined.");
    }
}

fn calculate_duration_until_next_run() -> std::time::Duration {
    let now = Utc::now();
    let next_run = (now + Duration::days(1) + Duration::minutes(2)) // In case we run a tad too early, adding two minutes here means it will still be later
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .expect("Should never return None when passing 0's.");
    let seconds_until_midnight = next_run
        .signed_duration_since(now.naive_utc())
        .num_seconds()
        .unsigned_abs();

    let seconds_within_12_hours = Duration::hours(12).num_seconds().unsigned_abs();
    if seconds_until_midnight > seconds_within_12_hours {
        std::time::Duration::from_secs(seconds_until_midnight - seconds_within_12_hours)
    } else {
        std::time::Duration::from_secs(seconds_until_midnight)
    }
}

/// Writes a consistent copy of the database to `target`, which must not exist yet.
///
/// Copying the database file itself would miss commits which only live in the write-ahead log.
async fn create_database_snapshot(
    database: &Pool<Sqlite>,
    target: &Path,
) -> Result<(), sqlx::Error> {
    sqlx::query("VACUUM INTO ?")
        .bind(target.to_string_lossy().into_owned())
        .execute(database)
        .await?;
    Ok(())
}

async fn upload_backup(ctx: Arc<Context>, database: &Pool<Sqlite>, channel_id: u64) {
    let filename = format!(
        "pokerolebot-backup-{}.sqlite",
        Utc::now().format("%Y-%m-%d-%H-%M")
    );
    let snapshot_path: PathBuf = std::env::temp_dir().join(&filename);
    // Left over if the bot was stopped during an earlier upload within the same minute.
    let _ = tokio::fs::remove_file(&snapshot_path).await;

    if let Err(e) = create_database_snapshot(database, &snapshot_path).await {
        send_error_to_log_channel(&ctx, format!("Failed to create database snapshot: {e}")).await;
    } else {
        send_backup(&ctx, channel_id, &snapshot_path, filename).await;
    }

    // May not exist if creating the snapshot failed.
    let _ = tokio::fs::remove_file(&snapshot_path).await;
}

async fn send_backup(ctx: &Context, channel_id: u64, snapshot_path: &Path, filename: String) {
    let channel = ChannelId::from(channel_id);
    match tokio::fs::File::open(snapshot_path).await {
        Ok(file) => match CreateAttachment::file(&file, filename).await {
            Ok(create_attachment) => {
                let files = vec![create_attachment];

                let result = channel.send_files(ctx, files, CreateMessage::new()).await;
                if let Err(e) = result {
                    let _ = channel
                        .send_message(
                            ctx,
                            CreateMessage::new()
                                .content(format!("Failed to upload database backup: {}", e)),
                        )
                        .await;
                }
            }
            Err(e) => {
                send_error_to_log_channel(
                    ctx,
                    format!("Failed to create attachment for backup: {e:?}"),
                )
                .await;
            }
        },
        Err(e) => {
            send_error_to_log_channel(ctx, format!("Failed to open database snapshot: {e}")).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::create_database_snapshot;
    use crate::Error;
    use sqlx::SqlitePool;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

    //noinspection SqlResolve - test specific database
    /// Creates a snapshot while the data is only in the write-ahead log, then restores from it.
    #[sqlx::test]
    async fn snapshot_includes_data_which_is_still_in_the_wal(
        pool_options: SqlitePoolOptions,
        connect_options: SqliteConnectOptions,
    ) -> Result<(), Error> {
        let database = pool_options
            .max_connections(1)
            .connect_with(
                connect_options
                    .journal_mode(SqliteJournalMode::Wal)
                    .pragma("wal_autocheckpoint", "0"),
            )
            .await?;
        sqlx::query("CREATE TABLE backup_test (value INTEGER NOT NULL)")
            .execute(&database)
            .await?;
        sqlx::query("INSERT INTO backup_test (value) VALUES (42)")
            .execute(&database)
            .await?;

        let snapshot_path = std::env::temp_dir().join(format!(
            "pokerolebot-snapshot-test-{}.sqlite",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&snapshot_path);
        create_database_snapshot(&database, &snapshot_path).await?;

        let restored =
            SqlitePool::connect_with(SqliteConnectOptions::new().filename(&snapshot_path)).await?;
        let value: i64 = sqlx::query_scalar("SELECT value FROM backup_test")
            .fetch_one(&restored)
            .await?;
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&restored)
            .await?;
        restored.close().await;
        std::fs::remove_file(&snapshot_path)?;

        assert_eq!(42, value);
        assert_eq!("ok", integrity);
        Ok(())
    }
}
