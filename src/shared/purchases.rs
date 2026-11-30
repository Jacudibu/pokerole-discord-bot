//! Purchases which exchange currency for a character upgrade.
//! Payment and upgrade share one transaction, so either both happen or neither does.

use sqlx::{Pool, Sqlite, SqliteTransaction};
use std::fmt;

/// Why a purchase did not happen. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum PurchaseError {
    InsufficientFunds,
    /// The backpack was upgraded since the price was quoted.
    BackpackChanged,
    AlreadyUnlocked,
    Database(sqlx::Error),
}

impl fmt::Display for PurchaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PurchaseError::InsufficientFunds => write!(f, "insufficient funds"),
            PurchaseError::BackpackChanged => write!(f, "backpack upgrade count changed"),
            PurchaseError::AlreadyUnlocked => write!(f, "hidden ability already unlocked"),
            PurchaseError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for PurchaseError {}

impl From<sqlx::Error> for PurchaseError {
    fn from(value: sqlx::Error) -> Self {
        PurchaseError::Database(value)
    }
}

/// Buys the next backpack upgrade.
///
/// Fails if their upgrade count is no longer `current_upgrade_count`,
/// or if the character can no longer afford the price.
pub async fn purchase_backpack_upgrade(
    database: &Pool<Sqlite>,
    character_id: i64,
    currency_id: i64,
    price: i64,
    current_upgrade_count: i64,
) -> Result<(), PurchaseError> {
    let mut transaction = database.begin().await?;
    let result = sqlx::query!(
        "UPDATE character SET backpack_upgrade_count = backpack_upgrade_count + 1 WHERE id = ? AND backpack_upgrade_count = ?",
        character_id,
        current_upgrade_count,
    )
    .execute(&mut *transaction)
    .await?;

    // Dropping the transaction without committing rolls the upgrade back.
    if result.rows_affected() != 1 {
        return Err(PurchaseError::BackpackChanged);
    }
    withdraw_price(&mut transaction, character_id, currency_id, price).await?;

    transaction.commit().await?;
    Ok(())
}

/// Unlocks a character's hidden ability.
///
/// Fails if their hidden ability is already unlocked,
/// or if the character can no longer afford the price.
pub async fn purchase_hidden_ability_unlock(
    database: &Pool<Sqlite>,
    character_id: i64,
    currency_id: i64,
    price: i64,
) -> Result<(), PurchaseError> {
    let mut transaction = database.begin().await?;
    let result = sqlx::query!(
        "UPDATE character SET is_hidden_ability_unlocked = true WHERE id = ? AND is_hidden_ability_unlocked = false",
        character_id,
    )
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() != 1 {
        return Err(PurchaseError::AlreadyUnlocked);
    }
    withdraw_price(&mut transaction, character_id, currency_id, price).await?;

    transaction.commit().await?;
    Ok(())
}

async fn withdraw_price(
    transaction: &mut SqliteTransaction<'_>,
    character_id: i64,
    currency_id: i64,
    price: i64,
) -> Result<(), PurchaseError> {
    let result = sqlx::query!(
        "UPDATE currency_character SET amount = amount - ? WHERE character_id = ? AND currency_id = ? AND amount >= ?",
        price,
        character_id,
        currency_id,
        price,
    )
    .execute(&mut **transaction)
    .await?;

    if result.rows_affected() != 1 {
        return Err(PurchaseError::InsufficientFunds);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::shared::data::Data;
    use crate::shared::purchases::{
        PurchaseError, purchase_backpack_upgrade, purchase_hidden_ability_unlock,
    };
    use crate::{Error, database_mocks};
    use sqlx::{Pool, Sqlite};

    const GUILD_ID: i64 = 100;
    // The guild mock creates its default currency with the guild's id.
    const CURRENCY_ID: i64 = GUILD_ID;
    const USER_ID: i64 = 200;
    const CHARACTER_ID: i64 = 300;

    async fn setup(db: Pool<Sqlite>, money: Option<i64>) -> Result<Data, Error> {
        let data = database_mocks::create_mock::data(db).await;
        database_mocks::create_mock::guild(&data.database, GUILD_ID).await;
        database_mocks::create_mock::user(&data.database, USER_ID).await;
        let name = String::from("Test Character");
        database_mocks::create_mock::character(&data, GUILD_ID, USER_ID, CHARACTER_ID, &name).await;

        if let Some(money) = money {
            sqlx::query(
                "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
            )
            .bind(CHARACTER_ID)
            .bind(CURRENCY_ID)
            .bind(money)
            .execute(&data.database)
            .await?;
        }

        Ok(data)
    }

    /// Returns (money, backpack upgrade count, is hidden ability unlocked)
    async fn state(data: &Data) -> Result<(Option<i64>, i64, bool), Error> {
        let money = sqlx::query_scalar(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
        )
        .bind(CHARACTER_ID)
        .bind(CURRENCY_ID)
        .fetch_optional(&data.database)
        .await?;

        let (upgrades, unlocked) = sqlx::query_as(
            "SELECT backpack_upgrade_count, is_hidden_ability_unlocked FROM character WHERE id = ?",
        )
        .bind(CHARACTER_ID)
        .fetch_one(&data.database)
        .await?;

        Ok((money, upgrades, unlocked))
    }

    #[sqlx::test]
    async fn backpack_upgrade_takes_money_and_upgrades(db: Pool<Sqlite>) -> Result<(), Error> {
        let data = setup(db, Some(700)).await?;

        purchase_backpack_upgrade(&data.database, CHARACTER_ID, CURRENCY_ID, 500, 0).await?;
        assert_eq!((Some(200), 1, false), state(&data).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn backpack_upgrade_with_outdated_count_keeps_money(
        db: Pool<Sqlite>,
    ) -> Result<(), Error> {
        let data = setup(db, Some(700)).await?;

        let result =
            purchase_backpack_upgrade(&data.database, CHARACTER_ID, CURRENCY_ID, 500, 1).await;

        assert!(matches!(result, Err(PurchaseError::BackpackChanged)));
        assert_eq!((Some(700), 0, false), state(&data).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn hidden_ability_can_only_be_bought_once(db: Pool<Sqlite>) -> Result<(), Error> {
        let data = setup(db, Some(2000)).await?;

        purchase_hidden_ability_unlock(&data.database, CHARACTER_ID, CURRENCY_ID, 2000).await?;
        let result =
            purchase_hidden_ability_unlock(&data.database, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(result, Err(PurchaseError::AlreadyUnlocked)));
        assert_eq!((Some(0), 0, true), state(&data).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn purchases_with_too_little_money_change_nothing(db: Pool<Sqlite>) -> Result<(), Error> {
        let data = setup(db, Some(100)).await?;

        let backpack =
            purchase_backpack_upgrade(&data.database, CHARACTER_ID, CURRENCY_ID, 500, 0).await;
        let ability =
            purchase_hidden_ability_unlock(&data.database, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(backpack, Err(PurchaseError::InsufficientFunds)));
        assert!(matches!(ability, Err(PurchaseError::InsufficientFunds)));
        assert_eq!((Some(100), 0, false), state(&data).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn purchases_without_a_currency_row_change_nothing(
        db: Pool<Sqlite>,
    ) -> Result<(), Error> {
        let data = setup(db, None).await?;

        let backpack =
            purchase_backpack_upgrade(&data.database, CHARACTER_ID, CURRENCY_ID, 500, 0).await;
        let ability =
            purchase_hidden_ability_unlock(&data.database, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(backpack, Err(PurchaseError::InsufficientFunds)));
        assert!(matches!(ability, Err(PurchaseError::InsufficientFunds)));
        assert_eq!((None, 0, false), state(&data).await?);
        Ok(())
    }
}
