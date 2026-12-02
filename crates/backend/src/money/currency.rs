use crate::errors::DatabaseError;
use sqlx::{Pool, Sqlite};

pub struct CurrencyEntity {
    pub id: i64,
    pub name: String,
    pub emoji: String,
}

pub async fn get_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
) -> Result<CurrencyEntity, DatabaseError> {
    let result = sqlx::query_as!(
        CurrencyEntity,
        "SELECT id, name, emoji FROM currency WHERE guild_id = ? AND name like ?",
        guild_id,
        name,
    )
    .fetch_optional(database)
    .await;

    match result {
        Ok(record) => {
            if let Some(record) = record {
                Ok(record)
            } else {
                Err(DatabaseError::new(format!(
                    "Was unable to find a currency for guild {guild_id} named {name}."
                )))
            }
        }
        Err(e) => Err(DatabaseError::new(format!(
            "Was unable to find a currency for guild {guild_id} named {name}: {e:?}"
        ))),
    }
}

pub async fn get_guild_default_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
) -> Result<CurrencyEntity, DatabaseError> {
    let default_currency_id = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error whilst querying default currency for guild {guild_id}: {e:?}"
        ))
    })?
    .and_then(|x| x.default_currency_id)
    .ok_or_else(|| {
        DatabaseError::new(format!(
            "Unable to find a default currency for guild {guild_id}!"
        ))
    })?;

    sqlx::query_as!(
        CurrencyEntity,
        "SELECT id, name, emoji FROM currency WHERE id = ?",
        default_currency_id,
    )
    .fetch_one(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Unable to find the default currency {default_currency_id} of guild {guild_id}: {e:?}"
        ))
    })
}
