//! Purchases which exchange currency for a character upgrade.
//! A quote says what it costs, applying it checks again.
//! Payment and upgrade share one transaction, so either both happen or neither does.

use sqlx::{Pool, Sqlite, SqliteTransaction};
use std::fmt;

/// Why a purchase did not happen. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum PurchaseError {
    /// Only the owner of a character may buy things for them.
    NotYourCharacter,
    InsufficientFunds,
    /// The backpack was upgraded since the price was quoted.
    BackpackChanged,
    AlreadyUnlocked,
    Database(sqlx::Error),
}

impl fmt::Display for PurchaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PurchaseError::NotYourCharacter => write!(f, "character belongs to someone else"),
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

pub const DEFAULT_BACKPACK_SLOTS: i64 = 6;
const BACKPACK_BASE_PRICE: i64 = 500;
const BACKPACK_PRICE_PER_UPGRADE: i64 = 500;

/// What the next backpack upgrade of a character would be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackpackQuote {
    pub price: i64,
    pub owned_money: i64,
    pub target_slots: i64,
    current_upgrade_count: i64,
}

impl BackpackQuote {
    pub fn is_affordable(&self) -> bool {
        self.owned_money >= self.price
    }
}

/// Fails with [PurchaseError::NotYourCharacter] if `user_id` doesn't own the character.
pub async fn quote_backpack_upgrade(
    database: &Pool<Sqlite>,
    user_id: i64,
    character_id: i64,
    currency_id: i64,
) -> Result<BackpackQuote, PurchaseError> {
    let record = sqlx::query!(
        "SELECT backpack_upgrade_count, user_id FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    if record.user_id != user_id {
        return Err(PurchaseError::NotYourCharacter);
    }

    let upgrades = record.backpack_upgrade_count;
    Ok(BackpackQuote {
        price: BACKPACK_BASE_PRICE + BACKPACK_PRICE_PER_UPGRADE * upgrades,
        owned_money: owned_money(database, character_id, currency_id).await?,
        target_slots: DEFAULT_BACKPACK_SLOTS + upgrades + 1,
        current_upgrade_count: upgrades,
    })
}

async fn owned_money(
    database: &Pool<Sqlite>,
    character_id: i64,
    currency_id: i64,
) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
        character_id,
        currency_id
    )
    .fetch_optional(database)
    .await?;
    // Characters who never owned this currency have no row for it.
    Ok(record.map_or(0, |record| record.amount))
}

/// Buys the quoted backpack upgrade.
///
/// Fails if `user_id` doesn't own the character, if their upgrade count has changed since the
/// quote, or if the character can no longer afford the price.
pub async fn purchase_backpack_upgrade(
    database: &Pool<Sqlite>,
    user_id: i64,
    character_id: i64,
    currency_id: i64,
    quote: &BackpackQuote,
) -> Result<(), PurchaseError> {
    let price = quote.price;
    let current_upgrade_count = quote.current_upgrade_count;
    let mut transaction = database.begin().await?;
    let result = sqlx::query!(
        "UPDATE character SET backpack_upgrade_count = backpack_upgrade_count + 1 WHERE id = ? AND user_id = ? AND backpack_upgrade_count = ?",
        character_id,
        user_id,
        current_upgrade_count,
    )
    .execute(&mut *transaction)
    .await?;

    // Dropping the transaction without committing rolls the upgrade back.
    if result.rows_affected() != 1 {
        ensure_owner(&mut transaction, user_id, character_id).await?;
        return Err(PurchaseError::BackpackChanged);
    }
    withdraw_price(&mut transaction, character_id, currency_id, price).await?;

    transaction.commit().await?;
    Ok(())
}

pub const HIDDEN_ABILITY_PRICE: i64 = 2000;

/// Whether a character could unlock their hidden ability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiddenAbilityQuote {
    pub price: i64,
    pub owned_money: i64,
    pub is_unlocked: bool,
}

impl HiddenAbilityQuote {
    pub fn is_affordable(&self) -> bool {
        self.owned_money >= self.price
    }
}

/// Fails with [PurchaseError::NotYourCharacter] if `user_id` doesn't own the character.
pub async fn quote_hidden_ability_unlock(
    database: &Pool<Sqlite>,
    user_id: i64,
    character_id: i64,
    currency_id: i64,
) -> Result<HiddenAbilityQuote, PurchaseError> {
    let record = sqlx::query!(
        "SELECT is_hidden_ability_unlocked, user_id FROM character WHERE id = ?",
        character_id
    )
    .fetch_one(database)
    .await?;
    if record.user_id != user_id {
        return Err(PurchaseError::NotYourCharacter);
    }

    Ok(HiddenAbilityQuote {
        price: HIDDEN_ABILITY_PRICE,
        owned_money: owned_money(database, character_id, currency_id).await?,
        is_unlocked: record.is_hidden_ability_unlocked,
    })
}

/// Unlocks a character's hidden ability.
///
/// Fails if `user_id` doesn't own the character, if their hidden ability is already unlocked,
/// or if the character can no longer afford the price.
pub async fn purchase_hidden_ability_unlock(
    database: &Pool<Sqlite>,
    user_id: i64,
    character_id: i64,
    currency_id: i64,
    price: i64,
) -> Result<(), PurchaseError> {
    let mut transaction = database.begin().await?;
    let result = sqlx::query!(
        "UPDATE character SET is_hidden_ability_unlocked = true WHERE id = ? AND user_id = ? AND is_hidden_ability_unlocked = false",
        character_id,
        user_id,
    )
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() != 1 {
        ensure_owner(&mut transaction, user_id, character_id).await?;
        return Err(PurchaseError::AlreadyUnlocked);
    }
    withdraw_price(&mut transaction, character_id, currency_id, price).await?;

    transaction.commit().await?;
    Ok(())
}

/// Tells a failed purchase of someone else's character apart from the other reasons.
/// Runs after the write, so the transaction already holds the write lock.
async fn ensure_owner(
    transaction: &mut SqliteTransaction<'_>,
    user_id: i64,
    character_id: i64,
) -> Result<(), PurchaseError> {
    let record = sqlx::query!("SELECT user_id FROM character WHERE id = ?", character_id)
        .fetch_one(&mut **transaction)
        .await?;
    if record.user_id != user_id {
        return Err(PurchaseError::NotYourCharacter);
    }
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
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const OWNER_ID: i64 = 1;
    const STRANGER_ID: i64 = 9;
    const CHARACTER_ID: i64 = 3;
    const CURRENCY_ID: i64 = 4;

    async fn setup(db: &Pool<Sqlite>, money: Option<i64>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO guild (id) VALUES (2)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (1, 2)")
            .execute(db)
            .await?;
        sqlx::query!("INSERT INTO currency (id, guild_id, name, emoji) VALUES (4, 2, 'Poke', 'P')")
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id) \
             VALUES (3, 1, 2, 'Ash', 0, 0, 0, 25)"
        )
        .execute(db)
        .await?;

        if let Some(money) = money {
            sqlx::query!(
                "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (3, 4, ?)",
                money
            )
            .execute(db)
            .await?;
        }
        Ok(())
    }

    /// Returns (money, backpack upgrade count, is hidden ability unlocked)
    async fn state(db: &Pool<Sqlite>) -> Result<(Option<i64>, i64, bool), sqlx::Error> {
        let money = sqlx::query_scalar(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
        )
        .bind(CHARACTER_ID)
        .bind(CURRENCY_ID)
        .fetch_optional(db)
        .await?;

        let (upgrades, unlocked) = sqlx::query_as(
            "SELECT backpack_upgrade_count, is_hidden_ability_unlocked FROM character WHERE id = ?",
        )
        .bind(CHARACTER_ID)
        .fetch_one(db)
        .await?;

        Ok((money, upgrades, unlocked))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn backpack_upgrades_get_more_expensive(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(700)).await?;

        let first = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        assert_eq!(
            (500, 7, true),
            (first.price, first.target_slots, first.is_affordable())
        );
        purchase_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, &first).await?;
        assert_eq!((Some(200), 1, false), state(&db).await?);

        let second = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        assert_eq!(
            (1000, 8, false),
            (second.price, second.target_slots, second.is_affordable())
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn outdated_backpack_quote_keeps_money(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(2000)).await?;
        let quote = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        purchase_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, &quote).await?;

        let result =
            purchase_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, &quote).await;

        assert!(matches!(result, Err(PurchaseError::BackpackChanged)));
        assert_eq!((Some(1500), 1, false), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn hidden_ability_quote_knows_whether_it_is_unlocked(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(2000)).await?;

        let before = quote_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        assert_eq!((false, true), (before.is_unlocked, before.is_affordable()));
        purchase_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, before.price)
            .await?;

        let after = quote_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        assert_eq!((true, false), (after.is_unlocked, after.is_affordable()));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn hidden_ability_can_only_be_bought_once(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(2000)).await?;

        purchase_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, 2000).await?;
        let result =
            purchase_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(result, Err(PurchaseError::AlreadyUnlocked)));
        assert_eq!((Some(0), 0, true), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn purchases_with_too_little_money_change_nothing(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(100)).await?;
        let quote = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;

        let backpack =
            purchase_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, &quote).await;
        let ability =
            purchase_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(backpack, Err(PurchaseError::InsufficientFunds)));
        assert!(matches!(ability, Err(PurchaseError::InsufficientFunds)));
        assert_eq!((Some(100), 0, false), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn purchases_without_a_currency_row_change_nothing(db: Pool<Sqlite>) -> TestResult {
        setup(&db, None).await?;
        let quote = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;
        assert_eq!(0, quote.owned_money);

        let backpack =
            purchase_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, &quote).await;
        let ability =
            purchase_hidden_ability_unlock(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(backpack, Err(PurchaseError::InsufficientFunds)));
        assert!(matches!(ability, Err(PurchaseError::InsufficientFunds)));
        assert_eq!((None, 0, false), state(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn strangers_get_no_quotes(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(5000)).await?;

        let backpack = quote_backpack_upgrade(&db, STRANGER_ID, CHARACTER_ID, CURRENCY_ID).await;
        let ability =
            quote_hidden_ability_unlock(&db, STRANGER_ID, CHARACTER_ID, CURRENCY_ID).await;

        assert!(matches!(backpack, Err(PurchaseError::NotYourCharacter)));
        assert!(matches!(ability, Err(PurchaseError::NotYourCharacter)));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn strangers_cannot_spend_the_money_of_a_character(db: Pool<Sqlite>) -> TestResult {
        setup(&db, Some(5000)).await?;
        let quote = quote_backpack_upgrade(&db, OWNER_ID, CHARACTER_ID, CURRENCY_ID).await?;

        let backpack =
            purchase_backpack_upgrade(&db, STRANGER_ID, CHARACTER_ID, CURRENCY_ID, &quote).await;
        let ability =
            purchase_hidden_ability_unlock(&db, STRANGER_ID, CHARACTER_ID, CURRENCY_ID, 2000).await;

        assert!(matches!(backpack, Err(PurchaseError::NotYourCharacter)));
        assert!(matches!(ability, Err(PurchaseError::NotYourCharacter)));
        assert_eq!((Some(5000), 0, false), state(&db).await?);
        Ok(())
    }
}
