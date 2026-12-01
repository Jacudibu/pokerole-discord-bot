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
