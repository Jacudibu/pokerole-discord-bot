use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use sqlx::{Pool, Sqlite};

use crate::shared::cache::Cache;
use crate::shared::game_data::MultiSourceGameData;

pub struct Data {
    pub database: Pool<Sqlite>,
    pub game: Arc<MultiSourceGameData>,
    pub cache: Arc<Cache>,
    pub is_backup_thread_running: AtomicBool,
    pub is_status_update_thread_running: AtomicBool,
    pub is_weekly_reset_thread_running: AtomicBool,
    pub is_monthly_reset_thread_running: AtomicBool,
}

impl Data {
    pub async fn new(database: Pool<Sqlite>, game: Arc<MultiSourceGameData>) -> Self {
        let result = Data {
            database,
            game,
            cache: Arc::new(Cache::default()),
            is_status_update_thread_running: AtomicBool::new(false),
            is_backup_thread_running: AtomicBool::new(false),
            is_weekly_reset_thread_running: AtomicBool::new(false),
            is_monthly_reset_thread_running: AtomicBool::new(false),
        };

        result
    }
}
