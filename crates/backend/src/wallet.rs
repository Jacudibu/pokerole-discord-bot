use crate::currency;
use crate::errors::DatabaseError;
use sqlx::{Pool, Sqlite};
use std::fmt;

/// Who is trying to do something.
pub struct Actor {
    pub user_id: i64,
    pub is_gm: bool,
}

pub struct WithdrawRequest {
    pub guild_id: i64,
    pub wallet_id: i64,
    pub wallet_name: String,
    pub character_id: i64,
    pub character_name: String,
    pub currency_name: String,
    pub amount: i64,
}

#[derive(Debug, PartialEq)]
pub struct Withdrawal {
    pub wallet_name: String,
    pub character_name: String,
    pub currency_emoji: String,
    pub amount: i64,
}

/// Describes why a withdrawal did not happen. Nothing has been changed in any of these cases,
/// except possibly for [WithdrawError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum WithdrawError {
    /// The actor is neither an owner of the wallet nor a GM.
    NotAllowed,
    OwnershipCheckFailed(sqlx::Error),
    InsufficientFunds {
        wallet_name: String,
        currency_emoji: String,
        requested: i64,
        available: i64,
    },
    /// Looking up the currency, or reading or writing a balance failed.
    Currency(DatabaseError),
    Database(sqlx::Error),
}

impl fmt::Display for WithdrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WithdrawError::NotAllowed => write!(f, "not allowed to withdraw from this wallet"),
            WithdrawError::OwnershipCheckFailed(e) => write!(f, "ownership check failed: {e}"),
            WithdrawError::InsufficientFunds {
                requested,
                available,
                ..
            } => write!(
                f,
                "insufficient funds: {requested} requested, {available} available"
            ),
            WithdrawError::Currency(e) => write!(f, "{e}"),
            WithdrawError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for WithdrawError {}

impl From<DatabaseError> for WithdrawError {
    fn from(value: DatabaseError) -> Self {
        WithdrawError::Currency(value)
    }
}

impl From<sqlx::Error> for WithdrawError {
    fn from(value: sqlx::Error) -> Self {
        WithdrawError::Database(value)
    }
}

/// Moves money from a wallet to a character.
pub async fn withdraw(
    database: &Pool<Sqlite>,
    actor: Actor,
    request: WithdrawRequest,
) -> Result<Withdrawal, WithdrawError> {
    if !actor.is_gm && !does_user_own_wallet(database, actor.user_id, request.wallet_id).await? {
        return Err(WithdrawError::NotAllowed);
    }

    let currency =
        currency::get_currency(database, request.guild_id, &request.currency_name).await?;

    let mut transaction = database.begin().await?;
    let wallet_amount =
        currency::get_currency_wallet_amount(&mut transaction, currency.id, request.wallet_id)
            .await?;
    if wallet_amount < request.amount {
        return Err(WithdrawError::InsufficientFunds {
            wallet_name: request.wallet_name,
            currency_emoji: currency.emoji,
            requested: request.amount,
            available: wallet_amount,
        });
    }
    let character_amount = currency::get_currency_character_amount(
        &mut transaction,
        currency.id,
        request.character_id,
    )
    .await?;

    currency::set_currency_wallet_amount(
        &mut transaction,
        currency.id,
        request.wallet_id,
        wallet_amount,
        wallet_amount - request.amount,
    )
    .await?;
    currency::set_currency_character_amount(
        &mut transaction,
        currency.id,
        request.character_id,
        character_amount,
        character_amount + request.amount,
    )
    .await?;
    transaction.commit().await?;

    Ok(Withdrawal {
        wallet_name: request.wallet_name,
        character_name: request.character_name,
        currency_emoji: currency.emoji,
        amount: request.amount,
    })
}

pub struct PayRequest {
    pub guild_id: i64,
    pub wallet_id: i64,
    pub wallet_name: String,
    pub character_id: i64,
    /// The user the paying character belongs to.
    pub character_user_id: i64,
    pub character_name: String,
    pub currency_name: String,
    pub amount: i64,
}

#[derive(Debug, PartialEq)]
pub struct Payment {
    pub wallet_name: String,
    pub character_name: String,
    pub currency_emoji: String,
    pub amount: i64,
}

/// Describes why a payment did not happen. Nothing has been changed in any of these cases,
/// except possibly for [PayError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum PayError {
    /// The paying character belongs to someone else.
    NotYourCharacter {
        character_name: String,
    },
    InsufficientFunds {
        character_name: String,
        currency_emoji: String,
        requested: i64,
        available: i64,
    },
    /// Looking up the currency, or reading or writing a balance failed.
    Currency(DatabaseError),
    Database(sqlx::Error),
}

impl fmt::Display for PayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PayError::NotYourCharacter { character_name } => {
                write!(f, "the character {character_name} belongs to someone else")
            }
            PayError::InsufficientFunds {
                requested,
                available,
                ..
            } => write!(
                f,
                "insufficient funds: {requested} requested, {available} available"
            ),
            PayError::Currency(e) => write!(f, "{e}"),
            PayError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for PayError {}

impl From<DatabaseError> for PayError {
    fn from(value: DatabaseError) -> Self {
        PayError::Currency(value)
    }
}

impl From<sqlx::Error> for PayError {
    fn from(value: sqlx::Error) -> Self {
        PayError::Database(value)
    }
}

/// Moves money from a character to a wallet.
/// Only the user the character belongs to may do this, which excludes GMs.
pub async fn pay(
    database: &Pool<Sqlite>,
    user_id: i64,
    request: PayRequest,
) -> Result<Payment, PayError> {
    if request.character_user_id != user_id {
        return Err(PayError::NotYourCharacter {
            character_name: request.character_name,
        });
    }

    let currency =
        currency::get_currency(database, request.guild_id, &request.currency_name).await?;

    let mut transaction = database.begin().await?;
    let character_amount = currency::get_currency_character_amount(
        &mut transaction,
        currency.id,
        request.character_id,
    )
    .await?;
    if character_amount < request.amount {
        return Err(PayError::InsufficientFunds {
            character_name: request.character_name,
            currency_emoji: currency.emoji,
            requested: request.amount,
            available: character_amount,
        });
    }
    let wallet_amount =
        currency::get_currency_wallet_amount(&mut transaction, currency.id, request.wallet_id)
            .await?;

    currency::set_currency_character_amount(
        &mut transaction,
        currency.id,
        request.character_id,
        character_amount,
        character_amount - request.amount,
    )
    .await?;
    currency::set_currency_wallet_amount(
        &mut transaction,
        currency.id,
        request.wallet_id,
        wallet_amount,
        wallet_amount + request.amount,
    )
    .await?;
    transaction.commit().await?;

    Ok(Payment {
        wallet_name: request.wallet_name,
        character_name: request.character_name,
        currency_emoji: currency.emoji,
        amount: request.amount,
    })
}

/// Whether any of the user's characters owns the wallet.
async fn does_user_own_wallet(
    database: &Pool<Sqlite>,
    user_id: i64,
    wallet_id: i64,
) -> Result<bool, WithdrawError> {
    let owner = sqlx::query!(
        "SELECT id FROM character WHERE user_id = ? AND id IN (\
                SELECT character_id FROM wallet_owner WHERE wallet_id = ?)",
        user_id,
        wallet_id
    )
    .fetch_optional(database)
    .await
    .map_err(WithdrawError::OwnershipCheckFailed)?;

    Ok(owner.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const CURRENCY_ID: i64 = 200;
    const WALLET_ID: i64 = 300;
    const CHARACTER_ID: i64 = 400;
    const OWNER_ID: i64 = 500;
    const OTHER_USER_ID: i64 = 600;
    const WALLET_BALANCE: i64 = 1000;

    // These fixtures don't use `database_mocks`, which depends on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO currency (id, guild_id, name, emoji) VALUES (?, ?, 'Gold', ':coin:')",
            CURRENCY_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, ?, 'Ash', 0, 0, 0)",
            CHARACTER_ID,
            OWNER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO wallet (id, name, guild_id, bot_message_channel_id, bot_message_id, creation_timestamp) VALUES (?, 'Team', ?, 0, 0, 0)",
            WALLET_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO wallet_owner (wallet_id, character_id) VALUES (?, ?)",
            WALLET_ID,
            CHARACTER_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO currency_wallet (wallet_id, currency_id, amount) VALUES (?, ?, ?)",
            WALLET_ID,
            CURRENCY_ID,
            WALLET_BALANCE
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn request(amount: i64) -> WithdrawRequest {
        WithdrawRequest {
            guild_id: GUILD_ID,
            wallet_id: WALLET_ID,
            wallet_name: "Team".into(),
            character_id: CHARACTER_ID,
            character_name: "Ash".into(),
            currency_name: "Gold".into(),
            amount,
        }
    }

    fn owner() -> Actor {
        Actor {
            user_id: OWNER_ID,
            is_gm: false,
        }
    }

    /// Returns the wallet and character balance.
    async fn balances(db: &Pool<Sqlite>) -> Result<(i64, i64), sqlx::Error> {
        let wallet = sqlx::query!(
            "SELECT amount FROM currency_wallet WHERE wallet_id = ? AND currency_id = ?",
            WALLET_ID,
            CURRENCY_ID
        )
        .fetch_one(db)
        .await?
        .amount;
        let character = sqlx::query!(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
            CHARACTER_ID,
            CURRENCY_ID
        )
        .fetch_optional(db)
        .await?
        .map_or(0, |x| x.amount);
        Ok((wallet, character))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn owner_can_withdraw(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = withdraw(&db, owner(), request(300)).await?;

        assert_eq!(
            Withdrawal {
                wallet_name: "Team".into(),
                character_name: "Ash".into(),
                currency_emoji: ":coin:".into(),
                amount: 300,
            },
            result
        );
        assert_eq!((700, 300), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gm_can_withdraw_without_owning_the_wallet(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let gm = Actor {
            user_id: OTHER_USER_ID,
            is_gm: true,
        };

        withdraw(&db, gm, request(WALLET_BALANCE)).await?;

        assert_eq!((0, WALLET_BALANCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn other_users_cannot_withdraw(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let stranger = Actor {
            user_id: OTHER_USER_ID,
            is_gm: false,
        };

        let result = withdraw(&db, stranger, request(300)).await;

        assert!(matches!(result, Err(WithdrawError::NotAllowed)));
        assert_eq!((WALLET_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn insufficient_funds_change_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = withdraw(&db, owner(), request(WALLET_BALANCE + 1)).await;

        assert!(matches!(
            result,
            Err(WithdrawError::InsufficientFunds {
                requested: 1001,
                available: WALLET_BALANCE,
                ..
            })
        ));
        assert_eq!((WALLET_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_currency_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let mut request = request(300);
        request.currency_name = "Silver".into();

        let result = withdraw(&db, owner(), request).await;

        assert!(matches!(result, Err(WithdrawError::Currency(_))));
        assert_eq!((WALLET_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    const CHARACTER_BALANCE: i64 = 500;

    async fn create_payment_fixture(db: &Pool<Sqlite>) -> TestResult {
        create_fixture(db).await?;
        sqlx::query!(
            "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
            CHARACTER_ID,
            CURRENCY_ID,
            CHARACTER_BALANCE
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn payment_request(amount: i64) -> PayRequest {
        PayRequest {
            guild_id: GUILD_ID,
            wallet_id: WALLET_ID,
            wallet_name: "Team".into(),
            character_id: CHARACTER_ID,
            character_user_id: OWNER_ID,
            character_name: "Ash".into(),
            currency_name: "Gold".into(),
            amount,
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn character_owner_can_pay(db: Pool<Sqlite>) -> TestResult {
        create_payment_fixture(&db).await?;

        let result = pay(&db, OWNER_ID, payment_request(300)).await?;

        assert_eq!(
            Payment {
                wallet_name: "Team".into(),
                character_name: "Ash".into(),
                currency_emoji: ":coin:".into(),
                amount: 300,
            },
            result
        );
        assert_eq!((1300, 200), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_pay_with_someone_elses_character(db: Pool<Sqlite>) -> TestResult {
        create_payment_fixture(&db).await?;

        let result = pay(&db, OTHER_USER_ID, payment_request(300)).await;

        assert!(matches!(result, Err(PayError::NotYourCharacter { .. })));
        assert_eq!((WALLET_BALANCE, CHARACTER_BALANCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn payment_with_insufficient_funds_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_payment_fixture(&db).await?;

        let result = pay(&db, OWNER_ID, payment_request(CHARACTER_BALANCE + 1)).await;

        assert!(matches!(
            result,
            Err(PayError::InsufficientFunds {
                requested: 501,
                available: CHARACTER_BALANCE,
                ..
            })
        ));
        assert_eq!((WALLET_BALANCE, CHARACTER_BALANCE), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn payment_in_unknown_currency_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_payment_fixture(&db).await?;
        let mut request = payment_request(300);
        request.currency_name = "Silver".into();

        let result = pay(&db, OWNER_ID, request).await;

        assert!(matches!(result, Err(PayError::Currency(_))));
        assert_eq!((WALLET_BALANCE, CHARACTER_BALANCE), balances(&db).await?);
        Ok(())
    }
}
