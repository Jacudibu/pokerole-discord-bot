use crate::errors::DatabaseError;
use sqlx::SqliteTransaction;

pub async fn get_currency_character_amount(
    transaction: &mut SqliteTransaction<'_>,
    currency_id: i64,
    character_id: i64,
) -> Result<i64, DatabaseError> {
    let result = sqlx::query!(
        "SELECT amount FROM currency_character WHERE currency_id = ? AND character_id = ?",
        currency_id,
        character_id
    )
    .fetch_optional(&mut **transaction)
    .await;

    match result {
        Ok(record) => {
            if let Some(record) = record {
                Ok(record.amount)
            } else {
                Ok(0)
            }
        }
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst fetching currency {currency_id} for character {character_id}: {e:?}"
        ))),
    }
}

pub async fn set_currency_character_amount(
    transaction: &mut SqliteTransaction<'_>,
    currency_id: i64,
    character_id: i64,
    old_amount: i64,
    new_amount: i64,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "
INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)
ON CONFLICT DO UPDATE SET amount = ? WHERE currency_id = ? AND character_id = ? AND amount = ?",
        character_id,
        currency_id,
        new_amount,
        new_amount,
        currency_id,
        character_id,
        old_amount,
    )
    .execute(&mut **transaction)
    .await;

    match result {
        Ok(result) => {
            if result.rows_affected() == 1 {
                return Ok(());
            }
            Err(DatabaseError::new(format!(
                "{} rows where affected when trying to update character {character_id} currency {currency_id} to {new_amount}",
                result.rows_affected()
            )))
        }
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst fetching currency {currency_id} for character {character_id}: {e:?}"
        ))),
    }
}

pub async fn get_currency_wallet_amount(
    transaction: &mut SqliteTransaction<'_>,
    currency_id: i64,
    wallet_id: i64,
) -> Result<i64, DatabaseError> {
    let result = sqlx::query!(
        "SELECT amount FROM currency_wallet WHERE currency_id = ? AND wallet_id = ?",
        currency_id,
        wallet_id
    )
    .fetch_optional(&mut **transaction)
    .await;

    match result {
        Ok(record) => {
            if let Some(record) = record {
                Ok(record.amount)
            } else {
                Ok(0)
            }
        }
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst fetching currency {currency_id} for wallet {wallet_id}: {e:?}"
        ))),
    }
}

pub async fn set_currency_wallet_amount(
    transaction: &mut SqliteTransaction<'_>,
    currency_id: i64,
    wallet_id: i64,
    old_amount: i64,
    new_amount: i64,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "
INSERT INTO currency_wallet (wallet_id, currency_id, amount) VALUES (?, ?, ?)
ON CONFLICT DO UPDATE SET amount = ? WHERE currency_id = ? AND wallet_id = ? AND amount = ?",
        wallet_id,
        currency_id,
        new_amount,
        new_amount,
        currency_id,
        wallet_id,
        old_amount,
    )
    .execute(&mut **transaction)
    .await;

    match result {
        Ok(result) => {
            if result.rows_affected() == 1 {
                return Ok(());
            }
            Err(DatabaseError::new(format!(
                "{} rows where affected when trying to update wallet {wallet_id} currency {currency_id} to {new_amount}",
                result.rows_affected()
            )))
        }
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst fetching currency {currency_id} for wallet {wallet_id}: {e:?}"
        ))),
    }
}
