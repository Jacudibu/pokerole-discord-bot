//! Setting up and maintaining wallets.

use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct CreateWalletRequest {
    pub guild_id: i64,
    pub name: String,
    /// The channel of the message which displays the wallet.
    pub post_channel_id: i64,
    /// The message which displays the wallet.
    pub post_message_id: i64,
}

#[derive(Debug)]
pub enum CreateWalletError {
    /// The server already has a wallet with this name.
    NameTaken,
    Database(sqlx::Error),
}

impl fmt::Display for CreateWalletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateWalletError::NameTaken => write!(f, "the wallet name is already taken"),
            CreateWalletError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for CreateWalletError {}

impl From<sqlx::Error> for CreateWalletError {
    fn from(value: sqlx::Error) -> Self {
        if is_unique_violation(&value) {
            CreateWalletError::NameTaken
        } else {
            CreateWalletError::Database(value)
        }
    }
}

/// Creates an empty wallet without owners and returns its id. The guild has to exist.
pub async fn create_wallet(
    database: &Pool<Sqlite>,
    request: CreateWalletRequest,
    now: i64,
) -> Result<i64, CreateWalletError> {
    let result = sqlx::query!(
        "INSERT INTO wallet (name, guild_id, bot_message_id, bot_message_channel_id, creation_timestamp) VALUES (?, ?, ?, ?, ?)",
        request.name,
        request.guild_id,
        request.post_message_id,
        request.post_channel_id,
        now,
    )
    .execute(database)
    .await?;

    Ok(result.last_insert_rowid())
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const NOW: i64 = 1_700_000_000;

    async fn create_guild(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        Ok(())
    }

    fn create_request() -> CreateWalletRequest {
        CreateWalletRequest {
            guild_id: GUILD_ID,
            name: "Team".into(),
            post_channel_id: 500,
            post_message_id: 400,
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_can_be_created(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;

        let id = create_wallet(&db, create_request(), NOW).await?;

        let wallet = sqlx::query!(
            "SELECT name, guild_id, bot_message_id, bot_message_channel_id, creation_timestamp FROM wallet WHERE id = ?",
            id
        )
        .fetch_one(&db)
        .await?;
        assert_eq!("Team", wallet.name);
        assert_eq!(GUILD_ID, wallet.guild_id);
        assert_eq!(400, wallet.bot_message_id);
        assert_eq!(500, wallet.bot_message_channel_id);
        assert_eq!(NOW, wallet.creation_timestamp);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_names_are_unique_per_guild(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;
        create_wallet(&db, create_request(), NOW).await?;

        let result = create_wallet(&db, create_request(), NOW).await;

        assert!(matches!(result, Err(CreateWalletError::NameTaken)));
        Ok(())
    }
}
