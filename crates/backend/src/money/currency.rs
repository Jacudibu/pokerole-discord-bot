use crate::errors::DatabaseError;
use sqlx::{Pool, Sqlite};
use std::fmt;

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
        "SELECT id, name, emoji FROM currency WHERE guild_id = ? AND name = ? COLLATE NOCASE",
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

pub async fn create_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
    emoji: &str,
) -> Result<(), DatabaseError> {
    sqlx::query!(
        "INSERT INTO currency (guild_id, name, emoji) VALUES (?, ?, ?)",
        guild_id,
        name,
        emoji
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to create currency for guild {guild_id} with name {name} and emoji {emoji:?}: {e:?}"
        ))
    })?;
    Ok(())
}

pub async fn update_currency(
    database: &Pool<Sqlite>,
    currency_id: i64,
    name: &str,
    emoji: &str,
) -> Result<(), DatabaseError> {
    sqlx::query!(
        "UPDATE currency SET name = ?, emoji = ? WHERE id = ?",
        name,
        emoji,
        currency_id,
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to update currency with id {currency_id} to name {name} and emoji {emoji:?}: {e:?}"
        ))
    })?;
    Ok(())
}

/// Names and amounts of everyone who still holds some of a currency.
#[derive(Debug, Default, PartialEq)]
pub struct CurrencyHolders {
    pub characters: Vec<(String, i64)>,
    pub wallets: Vec<(String, i64)>,
}

#[derive(Debug)]
pub enum DeleteCurrencyError {
    /// The server has no currency with that id.
    UnknownCurrency,
    IsDefault,
    StillHeld(CurrencyHolders),
    Database(String),
}

impl fmt::Display for DeleteCurrencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCurrency => f.write_str("This server has no such currency."),
            Self::IsDefault => f.write_str("Cannot delete the default currency of this server."),
            Self::StillHeld(holders) => {
                f.write_str(
                    "Cannot delete currency, as it is still being held by the following:\n",
                )?;
                if !holders.characters.is_empty() {
                    f.write_str("### Characters:\n")?;
                    for (name, amount) in &holders.characters {
                        writeln!(f, "- {name} : {amount}")?;
                    }
                    f.write_str("\n")?;
                }
                if !holders.wallets.is_empty() {
                    f.write_str("### Wallets:\n")?;
                    for (name, amount) in &holders.wallets {
                        writeln!(f, "- {name} : {amount}")?;
                    }
                }
                Ok(())
            }
            Self::Database(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for DeleteCurrencyError {}

impl From<sqlx::Error> for DeleteCurrencyError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(format!(
            "Error while trying to delete a currency: {error:?}"
        ))
    }
}

/// Deletes a currency of a server, unless it is the default one or somebody still holds some.
pub async fn delete_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
    currency_id: i64,
) -> Result<(), DeleteCurrencyError> {
    let mut transaction = database.begin().await?;
    // Writing first, so nobody can receive the currency between the checks and the deletion.
    // This also makes sure the currency belongs to this server.
    let result = sqlx::query!(
        "UPDATE currency SET name = name WHERE id = ? AND guild_id = ?",
        currency_id,
        guild_id
    )
    .execute(&mut *transaction)
    .await?;
    if result.rows_affected() != 1 {
        return Err(DeleteCurrencyError::UnknownCurrency);
    }

    let default_currency_id = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_one(&mut *transaction)
    .await?
    .default_currency_id;
    if default_currency_id == Some(currency_id) {
        return Err(DeleteCurrencyError::IsDefault);
    }

    let characters = sqlx::query!(
        "SELECT character.name, currency_character.amount \
         FROM currency_character JOIN character ON character.id = currency_character.character_id \
         WHERE currency_character.currency_id = ? AND currency_character.amount > 0",
        currency_id
    )
    .fetch_all(&mut *transaction)
    .await?;
    let wallets = sqlx::query!(
        "SELECT wallet.name, currency_wallet.amount \
         FROM currency_wallet JOIN wallet ON wallet.id = currency_wallet.wallet_id \
         WHERE currency_wallet.currency_id = ? AND currency_wallet.amount > 0",
        currency_id
    )
    .fetch_all(&mut *transaction)
    .await?;

    if !characters.is_empty() || !wallets.is_empty() {
        return Err(DeleteCurrencyError::StillHeld(CurrencyHolders {
            characters: characters.into_iter().map(|x| (x.name, x.amount)).collect(),
            wallets: wallets.into_iter().map(|x| (x.name, x.amount)).collect(),
        }));
    }

    sqlx::query!("DELETE FROM currency WHERE id = ?", currency_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_unused_non_default_currencies_are_deleted(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        create_currency(&db, 1, "Poke", "P").await?;
        create_currency(&db, 1, "Gems", "G").await?;
        let default = get_currency(&db, 1, "Poke").await?;
        let gems = get_currency(&db, 1, "Gems").await?;
        sqlx::query!(
            "UPDATE guild SET default_currency_id = ? WHERE id = 1",
            default.id
        )
        .execute(&db)
        .await?;

        assert!(matches!(
            delete_currency(&db, 1, default.id).await,
            Err(DeleteCurrencyError::IsDefault)
        ));

        delete_currency(&db, 1, gems.id).await?;
        assert!(get_currency(&db, 1, "Gems").await.is_err());
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn currencies_of_other_servers_are_not_deleted(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1), (2)")
            .execute(&db)
            .await?;
        create_currency(&db, 2, "Gems", "G").await?;
        let gems = get_currency(&db, 2, "Gems").await?;

        assert!(matches!(
            delete_currency(&db, 1, gems.id).await,
            Err(DeleteCurrencyError::UnknownCurrency)
        ));
        assert!(get_currency(&db, 2, "Gems").await.is_ok());
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn servers_without_a_default_can_delete_currencies(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        create_currency(&db, 1, "Gems", "G").await?;
        let gems = get_currency(&db, 1, "Gems").await?;

        delete_currency(&db, 1, gems.id).await?;
        assert!(get_currency(&db, 1, "Gems").await.is_err());
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn held_currencies_are_not_deleted(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        sqlx::query!("INSERT INTO user (id) VALUES (5)")
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id) \
             VALUES (3, 5, 1, 'Ash', 0, 0, 0, 25)"
        )
        .execute(&db)
        .await?;
        create_currency(&db, 1, "Gems", "G").await?;
        let gems = get_currency(&db, 1, "Gems").await?;
        sqlx::query!(
            "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (3, ?, 4)",
            gems.id
        )
        .execute(&db)
        .await?;

        assert!(matches!(
            delete_currency(&db, 1, gems.id).await,
            Err(DeleteCurrencyError::StillHeld(_))
        ));
        assert!(get_currency(&db, 1, "Gems").await.is_ok());
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn names_are_matched_exactly_but_ignoring_case(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        create_currency(&db, 1, "Gems", "G").await?;

        assert!(get_currency(&db, 1, "gems").await.is_ok());
        assert!(get_currency(&db, 1, "G%").await.is_err());
        assert!(get_currency(&db, 1, "G_ms").await.is_err());
        Ok(())
    }

    #[test]
    fn holders_are_listed() {
        let error = DeleteCurrencyError::StillHeld(CurrencyHolders {
            characters: vec![("Ash".to_string(), 5)],
            wallets: vec![("Guild".to_string(), 7)],
        });

        assert_eq!(
            "Cannot delete currency, as it is still being held by the following:\n### Characters:\n- Ash : 5\n\n### Wallets:\n- Guild : 7\n",
            error.to_string()
        );
    }
}
