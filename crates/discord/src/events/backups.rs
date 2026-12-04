//! Uploads a backup of the database to a channel on startup and twice a day.

use crate::error_log::send_error_to_log_channel;
use backend::backup;
use backend::schedule::next_backup;
use chrono::Utc;
use pokerole_discord_bot::Data;
use serenity::all::{ChannelId, Context, CreateAttachment, CreateMessage};
use sqlx::{Pool, Sqlite};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub fn start(ctx: &Context, data: &Data) {
    let Ok(channel_id) = std::env::var("DB_BACKUP_CHANNEL_ID") else {
        log::info!("Skipping database backups: DB_BACKUP_CHANNEL_ID is not defined.");
        return;
    };
    let Ok(channel_id) = channel_id.parse::<u64>() else {
        log::error!("Unable to parse DB_BACKUP_CHANNEL_ID into u64.");
        return;
    };
    if data.is_backup_thread_running.swap(true, Ordering::Relaxed) {
        return;
    }

    let ctx = ctx.clone();
    let database = data.database.clone();
    tokio::spawn(async move {
        loop {
            upload_backup(&ctx, &database, channel_id).await;

            let now = Utc::now();
            let wait = (next_backup(now) - now).to_std().unwrap_or_default();
            tokio::time::sleep(wait).await;
        }
    });
}

async fn upload_backup(ctx: &Context, database: &Pool<Sqlite>, channel_id: u64) {
    let filename = backup::file_name(Utc::now());
    let snapshot_path: PathBuf = std::env::temp_dir().join(&filename);
    // Left over if the bot was stopped during an earlier upload within the same minute.
    let _ = tokio::fs::remove_file(&snapshot_path).await;

    if let Err(e) = backup::create_database_snapshot(database, &snapshot_path).await {
        send_error_to_log_channel(ctx, format!("Failed to create database snapshot: {e}")).await;
    } else {
        send_backup(ctx, channel_id, &snapshot_path, filename).await;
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
