//! What a wallet currently looks like.

use sqlx::{Pool, Sqlite};
use std::fmt;

#[derive(Debug, PartialEq)]
pub struct CurrencyAmount {
    pub amount: i64,
    pub currency_emoji: String,
}

#[derive(Debug, PartialEq)]
pub struct WalletOverview {
    pub name: String,
    pub owner_names: Vec<String>,
    /// Only currencies the wallet holds something of.
    pub content: Vec<CurrencyAmount>,
    /// The channel of the message which displays the wallet.
    pub post_channel_id: i64,
    /// The message which displays the wallet.
    pub post_message_id: i64,
}

#[derive(Debug)]
pub enum WalletOverviewError {
    NotFound { wallet_id: i64 },
    Database(sqlx::Error),
}

impl fmt::Display for WalletOverviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WalletOverviewError::NotFound { wallet_id } => {
                write!(f, "wallet {wallet_id} not found")
            }
            WalletOverviewError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for WalletOverviewError {}

impl From<sqlx::Error> for WalletOverviewError {
    fn from(value: sqlx::Error) -> Self {
        WalletOverviewError::Database(value)
    }
}

pub async fn get_wallet_overview(
    database: &Pool<Sqlite>,
    wallet_id: i64,
) -> Result<WalletOverview, WalletOverviewError> {
    let wallet = sqlx::query!(
        "SELECT name, bot_message_id, bot_message_channel_id FROM wallet WHERE id = ?",
        wallet_id
    )
    .fetch_optional(database)
    .await?
    .ok_or(WalletOverviewError::NotFound { wallet_id })?;

    let owner_names = sqlx::query!(
        "SELECT character.name FROM character WHERE id in (\
                SELECT character_id FROM wallet_owner WHERE wallet_id = ?)",
        wallet_id
    )
    .fetch_all(database)
    .await?
    .into_iter()
    .map(|x| x.name)
    .collect();

    let content = sqlx::query!(
        "
SELECT currency_wallet.amount as amount, currency.emoji AS emoji
    FROM currency_wallet
JOIN currency
    ON currency.id = currency_wallet.currency_id
WHERE wallet_id = ?
ORDER BY currency.id",
        wallet_id
    )
    .fetch_all(database)
    .await?
    .into_iter()
    .filter(|x| x.amount > 0)
    .map(|x| CurrencyAmount {
        amount: x.amount,
        currency_emoji: x.emoji,
    })
    .collect();

    Ok(WalletOverview {
        name: wallet.name,
        owner_names,
        content,
        post_channel_id: wallet.bot_message_channel_id,
        post_message_id: wallet.bot_message_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (100)")
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO currency (id, guild_id, name, emoji) VALUES (1, 100, 'Gold', ':coin:'), (2, 100, 'Silver', ':silver:')"
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (200, 1, 100, 'Ash', 0, 0, 0)"
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO wallet (id, name, guild_id, bot_message_channel_id, bot_message_id, creation_timestamp) VALUES (300, 'Team', 100, 500, 400, 0)"
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn overview_lists_owners_and_held_currencies(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        sqlx::query!("INSERT INTO wallet_owner (wallet_id, character_id) VALUES (300, 200)")
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO currency_wallet (wallet_id, currency_id, amount) VALUES (300, 1, 25), (300, 2, 0)"
        )
        .execute(&db)
        .await?;

        let overview = get_wallet_overview(&db, 300).await?;

        assert_eq!(
            WalletOverview {
                name: "Team".into(),
                owner_names: vec!["Ash".into()],
                content: vec![CurrencyAmount {
                    amount: 25,
                    currency_emoji: ":coin:".into(),
                }],
                post_channel_id: 500,
                post_message_id: 400,
            },
            overview
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_wallet_is_reported(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let result = get_wallet_overview(&db, 301).await;

        assert!(matches!(
            result,
            Err(WalletOverviewError::NotFound { wallet_id: 301 })
        ));
        Ok(())
    }
}
