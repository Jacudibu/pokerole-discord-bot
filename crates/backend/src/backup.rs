//! Copies of the database to restore it from.

use chrono::{DateTime, Utc};
use sqlx::{Pool, Sqlite};
use std::path::Path;

/// The name of a backup made at `now`.
pub fn file_name(now: DateTime<Utc>) -> String {
    format!("pokerolebot-backup-{}.sqlite", now.format("%Y-%m-%d-%H-%M"))
}

/// Writes a consistent copy of the database to `target`, which must not exist yet.
///
/// Copying the database file itself would miss commits which only live in the write-ahead log.
pub async fn create_database_snapshot(
    database: &Pool<Sqlite>,
    target: &Path,
) -> Result<(), sqlx::Error> {
    sqlx::query("VACUUM INTO ?")
        .bind(target.to_string_lossy().into_owned())
        .execute(database)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type Error = Box<dyn std::error::Error + Send + Sync>;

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

    #[test]
    fn file_name_contains_the_time() {
        let now = "2026-12-04T09:05:59Z".parse().expect("valid test time");

        assert_eq!("pokerolebot-backup-2026-12-04-09-05.sqlite", file_name(now));
    }
}
