use crate::errors::DatabaseError;
use crate::money::{balances, currency};
use sqlx::{Pool, Sqlite};
use std::fmt;

pub struct GiveRequest {
    pub guild_id: i64,
    pub giver_id: i64,
    /// The user the giving character belongs to.
    pub giver_user_id: i64,
    pub giver_name: String,
    pub receiver_id: i64,
    pub receiver_name: String,
    pub currency_name: String,
    pub amount: i64,
}

#[derive(Debug, PartialEq)]
pub struct Gift {
    pub giver_name: String,
    pub receiver_name: String,
    pub currency_emoji: String,
    pub amount: i64,
}

/// Describes why nothing was given. Nothing has been changed in any of these cases,
/// except possibly for [GiveError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum GiveError {
    /// The giving character belongs to someone else.
    NotYourCharacter {
        character_name: String,
    },
    /// Giver and receiver are the same character.
    SameCharacter {
        currency_emoji: String,
        amount: i64,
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

impl fmt::Display for GiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GiveError::NotYourCharacter { character_name } => {
                write!(f, "the character {character_name} belongs to someone else")
            }
            GiveError::SameCharacter { .. } => write!(f, "giver and receiver are the same"),
            GiveError::InsufficientFunds {
                requested,
                available,
                ..
            } => write!(
                f,
                "insufficient funds: {requested} requested, {available} available"
            ),
            GiveError::Currency(e) => write!(f, "{e}"),
            GiveError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for GiveError {}

impl From<DatabaseError> for GiveError {
    fn from(value: DatabaseError) -> Self {
        GiveError::Currency(value)
    }
}

impl From<sqlx::Error> for GiveError {
    fn from(value: sqlx::Error) -> Self {
        GiveError::Database(value)
    }
}

/// Moves money from one character to another.
/// Only the user the giving character belongs to may do this, which excludes GMs.
pub async fn give(
    database: &Pool<Sqlite>,
    user_id: i64,
    request: GiveRequest,
) -> Result<Gift, GiveError> {
    if request.giver_user_id != user_id {
        return Err(GiveError::NotYourCharacter {
            character_name: request.giver_name,
        });
    }

    let currency =
        currency::get_currency(database, request.guild_id, &request.currency_name).await?;

    if request.giver_id == request.receiver_id {
        return Err(GiveError::SameCharacter {
            currency_emoji: currency.emoji,
            amount: request.amount,
        });
    }

    let mut transaction = database.begin().await?;
    let giver_amount =
        balances::get_currency_character_amount(&mut transaction, currency.id, request.giver_id)
            .await?;
    if giver_amount < request.amount {
        return Err(GiveError::InsufficientFunds {
            character_name: request.giver_name,
            currency_emoji: currency.emoji,
            requested: request.amount,
            available: giver_amount,
        });
    }
    let receiver_amount =
        balances::get_currency_character_amount(&mut transaction, currency.id, request.receiver_id)
            .await?;

    balances::set_currency_character_amount(
        &mut transaction,
        currency.id,
        request.giver_id,
        giver_amount,
        giver_amount - request.amount,
    )
    .await?;
    balances::set_currency_character_amount(
        &mut transaction,
        currency.id,
        request.receiver_id,
        receiver_amount,
        receiver_amount + request.amount,
    )
    .await?;
    transaction.commit().await?;

    Ok(Gift {
        giver_name: request.giver_name,
        receiver_name: request.receiver_name,
        currency_emoji: currency.emoji,
        amount: request.amount,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const CURRENCY_ID: i64 = 200;
    const GIVER_ID: i64 = 300;
    const RECEIVER_ID: i64 = 400;
    const GIVER_USER_ID: i64 = 500;
    const RECEIVER_USER_ID: i64 = 600;
    const GIVER_BALANCE: i64 = 1000;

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
            GIVER_ID,
            GIVER_USER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, ?, ?, 'Misty', 0, 0, 0)",
            RECEIVER_ID,
            RECEIVER_USER_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
            GIVER_ID,
            CURRENCY_ID,
            GIVER_BALANCE
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn request(amount: i64) -> GiveRequest {
        GiveRequest {
            guild_id: GUILD_ID,
            giver_id: GIVER_ID,
            giver_user_id: GIVER_USER_ID,
            giver_name: "Ash".into(),
            receiver_id: RECEIVER_ID,
            receiver_name: "Misty".into(),
            currency_name: "Gold".into(),
            amount,
        }
    }

    async fn balance(db: &Pool<Sqlite>, character_id: i64) -> Result<i64, sqlx::Error> {
        Ok(sqlx::query!(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
            character_id,
            CURRENCY_ID
        )
        .fetch_optional(db)
        .await?
        .map_or(0, |x| x.amount))
    }

    /// Returns the giver and receiver balance.
    async fn balances(db: &Pool<Sqlite>) -> Result<(i64, i64), sqlx::Error> {
        Ok((
            balance(db, GIVER_ID).await?,
            balance(db, RECEIVER_ID).await?,
        ))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn character_owner_can_give(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = give(&db, GIVER_USER_ID, request(300)).await?;

        assert_eq!(
            Gift {
                giver_name: "Ash".into(),
                receiver_name: "Misty".into(),
                currency_emoji: ":coin:".into(),
                amount: 300,
            },
            result
        );
        assert_eq!((700, 300), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_give_from_someone_elses_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = give(&db, RECEIVER_USER_ID, request(300)).await;

        assert!(matches!(result, Err(GiveError::NotYourCharacter { .. })));
        assert_eq!((GIVER_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn cannot_give_to_the_same_character(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let mut request = request(300);
        request.receiver_id = GIVER_ID;
        request.receiver_name = "Ash".into();

        let result = give(&db, GIVER_USER_ID, request).await;

        assert!(matches!(
            result,
            Err(GiveError::SameCharacter { amount: 300, .. })
        ));
        assert_eq!((GIVER_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn insufficient_funds_change_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = give(&db, GIVER_USER_ID, request(GIVER_BALANCE + 1)).await;

        assert!(matches!(
            result,
            Err(GiveError::InsufficientFunds {
                requested: 1001,
                available: GIVER_BALANCE,
                ..
            })
        ));
        assert_eq!((GIVER_BALANCE, 0), balances(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_currency_is_rejected(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let mut request = request(300);
        request.currency_name = "Silver".into();

        let result = give(&db, GIVER_USER_ID, request).await;

        assert!(matches!(result, Err(GiveError::Currency(_))));
        assert_eq!((GIVER_BALANCE, 0), balances(&db).await?);
        Ok(())
    }
}
