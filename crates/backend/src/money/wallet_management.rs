//! Setting up and maintaining wallets.

use sqlx::{Pool, Sqlite, SqliteConnection};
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
    /// The server already has a wallet with this name, ignoring case.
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
/// Names are unique per guild, ignoring case.
pub async fn create_wallet(
    database: &Pool<Sqlite>,
    request: CreateWalletRequest,
    now: i64,
) -> Result<i64, CreateWalletError> {
    // Takes the write lock right away, so nobody can claim the name between check and insert.
    let mut transaction = database.begin_with("BEGIN IMMEDIATE").await?;
    if is_name_taken(&mut transaction, request.guild_id, &request.name, None).await? {
        return Err(CreateWalletError::NameTaken);
    }

    let result = sqlx::query!(
        "INSERT INTO wallet (name, guild_id, bot_message_id, bot_message_channel_id, creation_timestamp) VALUES (?, ?, ?, ?, ?)",
        request.name,
        request.guild_id,
        request.post_message_id,
        request.post_channel_id,
        now,
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    Ok(result.last_insert_rowid())
}

#[derive(Debug)]
pub enum AddWalletOwnerError {
    /// The character already is an owner of the wallet.
    AlreadyOwner,
    Database(sqlx::Error),
}

impl fmt::Display for AddWalletOwnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddWalletOwnerError::AlreadyOwner => write!(f, "the character already is an owner"),
            AddWalletOwnerError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for AddWalletOwnerError {}

impl From<sqlx::Error> for AddWalletOwnerError {
    fn from(value: sqlx::Error) -> Self {
        if is_unique_violation(&value) {
            AddWalletOwnerError::AlreadyOwner
        } else {
            AddWalletOwnerError::Database(value)
        }
    }
}

/// Makes a character an owner of a wallet.
pub async fn add_wallet_owner(
    database: &Pool<Sqlite>,
    wallet_id: i64,
    character_id: i64,
) -> Result<(), AddWalletOwnerError> {
    sqlx::query!(
        "INSERT INTO wallet_owner (wallet_id, character_id) VALUES (?, ?)",
        wallet_id,
        character_id,
    )
    .execute(database)
    .await?;

    Ok(())
}

#[derive(Debug)]
pub enum RenameWalletError {
    /// The server already has another wallet with this name, ignoring case.
    NameTaken,
    Database(sqlx::Error),
}

impl fmt::Display for RenameWalletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenameWalletError::NameTaken => write!(f, "the wallet name is already taken"),
            RenameWalletError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for RenameWalletError {}

impl From<sqlx::Error> for RenameWalletError {
    fn from(value: sqlx::Error) -> Self {
        if is_unique_violation(&value) {
            RenameWalletError::NameTaken
        } else {
            RenameWalletError::Database(value)
        }
    }
}

/// Renames a wallet. Changing only the case of its own name is allowed.
pub async fn rename_wallet(
    database: &Pool<Sqlite>,
    wallet_id: i64,
    new_name: &str,
) -> Result<(), RenameWalletError> {
    let mut transaction = database.begin_with("BEGIN IMMEDIATE").await?;
    let guild_id = sqlx::query!("SELECT guild_id FROM wallet WHERE id = ?", wallet_id)
        .fetch_one(&mut *transaction)
        .await?
        .guild_id;
    if is_name_taken(&mut transaction, guild_id, new_name, Some(wallet_id)).await? {
        return Err(RenameWalletError::NameTaken);
    }

    sqlx::query!(
        "UPDATE wallet SET name = ? WHERE id = ?",
        new_name,
        wallet_id
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    Ok(())
}

/// Compares in Rust, as SQLite only ignores the case of ASCII letters.
/// This matches how commands look up wallets by name.
async fn is_name_taken(
    connection: &mut SqliteConnection,
    guild_id: i64,
    name: &str,
    ignored_wallet_id: Option<i64>,
) -> Result<bool, sqlx::Error> {
    let wallets = sqlx::query!("SELECT id, name FROM wallet WHERE guild_id = ?", guild_id)
        .fetch_all(connection)
        .await?;
    let lowercase_name = name.to_lowercase();

    Ok(wallets
        .iter()
        .any(|x| Some(x.id) != ignored_wallet_id && x.name.to_lowercase() == lowercase_name))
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

    const USER_ID: i64 = 200;
    const CHARACTER_ID: i64 = 300;

    /// Returns the id of a wallet without owners.
    async fn create_wallet_and_character(
        db: &Pool<Sqlite>,
    ) -> Result<i64, Box<dyn std::error::Error + Send + Sync>> {
        create_guild(db).await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, ?, 'Ash', 0, 0, 0)",
            CHARACTER_ID,
            USER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        Ok(create_wallet(db, create_request(), NOW).await?)
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn owner_can_be_added(db: Pool<Sqlite>) -> TestResult {
        let wallet_id = create_wallet_and_character(&db).await?;

        add_wallet_owner(&db, wallet_id, CHARACTER_ID).await?;

        let owner = sqlx::query!("SELECT wallet_id, character_id FROM wallet_owner")
            .fetch_one(&db)
            .await?;
        assert_eq!(wallet_id, owner.wallet_id);
        assert_eq!(CHARACTER_ID, owner.character_id);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn owner_cannot_be_added_twice(db: Pool<Sqlite>) -> TestResult {
        let wallet_id = create_wallet_and_character(&db).await?;
        add_wallet_owner(&db, wallet_id, CHARACTER_ID).await?;

        let result = add_wallet_owner(&db, wallet_id, CHARACTER_ID).await;

        assert!(matches!(result, Err(AddWalletOwnerError::AlreadyOwner)));
        Ok(())
    }

    async fn wallet_name(db: &Pool<Sqlite>, wallet_id: i64) -> Result<String, sqlx::Error> {
        Ok(
            sqlx::query!("SELECT name FROM wallet WHERE id = ?", wallet_id)
                .fetch_one(db)
                .await?
                .name,
        )
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_can_be_renamed(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;
        let id = create_wallet(&db, create_request(), NOW).await?;

        rename_wallet(&db, id, "Rockets").await?;

        assert_eq!("Rockets", wallet_name(&db, id).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_cannot_take_another_wallets_name(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;
        create_wallet(&db, create_request(), NOW).await?;
        let mut request = create_request();
        request.name = "Rockets".into();
        let id = create_wallet(&db, request, NOW).await?;

        let result = rename_wallet(&db, id, "Team").await;

        assert!(matches!(result, Err(RenameWalletError::NameTaken)));
        assert_eq!("Rockets", wallet_name(&db, id).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_names_ignore_case(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;
        let mut request = create_request();
        request.name = "Ärger".into();
        create_wallet(&db, request, NOW).await?;
        let id = create_wallet(&db, create_request(), NOW).await?;

        let mut request = create_request();
        request.name = "äRGER".into();
        let created = create_wallet(&db, request, NOW).await;
        let renamed = rename_wallet(&db, id, "ärger").await;

        assert!(matches!(created, Err(CreateWalletError::NameTaken)));
        assert!(matches!(renamed, Err(RenameWalletError::NameTaken)));
        assert_eq!("Team", wallet_name(&db, id).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn wallet_can_change_the_case_of_its_name(db: Pool<Sqlite>) -> TestResult {
        create_guild(&db).await?;
        let id = create_wallet(&db, create_request(), NOW).await?;

        rename_wallet(&db, id, "TEAM").await?;

        assert_eq!("TEAM", wallet_name(&db, id).await?);
        Ok(())
    }
}
