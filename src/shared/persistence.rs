use crate::Error;
use crate::shared::emoji;
use crate::shared::errors::{CommandInvocationError, DatabaseError};
use crate::shared::game_data::{BASE_DATA_ID, MultiSourceGameData};
use log::warn;
use sqlx::{Pool, Sqlite, SqliteTransaction};

pub struct UserDataSource {
    pub id: i64,
    pub name: String,
}

/// Returns a vec of all data sources available to the specified user, given the guilds they joined.
/// This is guaranteed to always contain at least the base data source.
#[must_use]
pub async fn get_user_data_sources(
    database: &Pool<Sqlite>,
    game_data: &MultiSourceGameData,
    user_id: i64,
) -> Vec<UserDataSource> {
    let mut result = vec![UserDataSource {
        id: game_data.base_data.id,
        name: game_data.base_data.name.clone(),
    }];

    let Ok(sources) = sqlx::query!(
        "
SELECT guild.id, guild.name, guild.data_source_id
FROM user_in_guild
JOIN guild ON guild.id = user_in_guild.guild_id
WHERE user_in_guild.user_id = ?",
        user_id
    )
    .fetch_all(database)
    .await
    else {
        return result;
    };

    // TODO: use guild.data_source_id, though currently that's never set anywhere
    let mut other_sources = sources
        .iter()
        .map(|x| game_data.custom_data.get(&x.id))
        .filter(|x| x.is_some())
        .map(|x| {
            let x = x.unwrap();
            UserDataSource {
                id: x.id,
                name: x.name.clone(),
            }
        })
        .collect::<Vec<_>>();

    result.append(&mut other_sources);

    result
}

/// Returns the id of the data source the user has actively selected in the data context picker.
pub async fn get_user_active_data_source_id(database: &Pool<Sqlite>, user_id: i64) -> i64 {
    match sqlx::query!(
        "SELECT last_data_source_id FROM user WHERE id == ?",
        user_id
    )
    .fetch_optional(database)
    .await
    {
        Ok(source) => {
            if let Some(record) = source {
                record.last_data_source_id.unwrap_or(BASE_DATA_ID)
            } else {
                BASE_DATA_ID
            }
        }
        Err(e) => {
            warn!(
                "fetch_optional returned an error for user_id {}: {e:?}",
                user_id
            );
            BASE_DATA_ID
        }
    }
}

pub async fn set_guild_dataset(
    database: &Pool<Sqlite>,
    guild_id: i64,
    dataset_id: i64,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "UPDATE guild SET data_source_id = ? WHERE id = ?",
        dataset_id,
        guild_id
    )
    .execute(database)
    .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to set guild {guild_id} data source to {dataset_id}: {e:?}"
    )))
}

pub async fn set_guild_name(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: String,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!("UPDATE guild SET name = ? WHERE id = ?", name, guild_id)
        .execute(database)
        .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to set guild {guild_id} name to {name}: {e:?}"
    )))
}

pub async fn set_guild_log_channel(
    database: &Pool<Sqlite>,
    guild_id: i64,
    channel: Option<i64>,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "UPDATE guild SET action_log_channel_id = ? WHERE id = ?",
        channel,
        guild_id
    )
    .execute(database)
    .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to set guild {guild_id} action log channel to {channel:?}: {e:?}"
    )))
}

pub async fn set_guild_default_role(
    database: &Pool<Sqlite>,
    guild_id: i64,
    role: Option<i64>,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "UPDATE guild SET default_member_role_id = ? WHERE id = ?",
        role,
        guild_id
    )
    .execute(database)
    .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to set guild {guild_id} default role to {role:?}: {e:?}"
    )))
}

pub async fn create_guild(database: &Pool<Sqlite>, guild_id: i64) -> Result<(), Error> {
    if let Err(e) = sqlx::query!("INSERT INTO guild (id) VALUES (?)", guild_id,)
        .execute(database)
        .await
    {
        return Err(Box::new(CommandInvocationError::new(format!(
            "Something went wrong whilst creating a new guild! {}",
            e
        ))));
    }

    match sqlx::query!(
        "INSERT INTO currency (id, guild_id, name, emoji) VALUES (?, ?, ?, ?) RETURNING *",
        Option::<i64>::None, // id is auto-generated
        guild_id,
        "Poke",
        emoji::POKE_COIN
    )
    .fetch_one(database)
    .await
    {
        Ok(default_currency_id) => {
            sqlx::query!(
                "UPDATE guild SET default_currency_id = ? WHERE id = ?",
                default_currency_id.id,
                guild_id
            )
            .execute(database)
            .await?;
        }
        Err(e) => {
            return Err(Box::new(CommandInvocationError::new(format!(
                "Something went wrong whilst creating default currency for new guild! {}",
                e
            ))));
        }
    }

    Ok(())
}

pub async fn create_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
    emoji: String,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "INSERT INTO currency (id, guild_id, name, emoji) VALUES(?, ?, ?, ?)",
        Option::<i64>::None, // ID is auto-generated
        guild_id,
        name,
        emoji
    )
    .execute(database)
    .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to create currency for guild {guild_id} with name {name} and emoji {emoji:?}: {e:?}"
    )))
}

pub async fn update_currency(
    database: &Pool<Sqlite>,
    currency_id: i64,
    name: &str,
    emoji: String,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!(
        "UPDATE currency SET name = ?, emoji = ? WHERE id = ?",
        name,
        emoji,
        currency_id,
    )
    .execute(database)
    .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to update currency with id {currency_id} to name {name} and emoji {emoji:?}: {e:?}"
    )))
}

pub async fn delete_currency(
    database: &Pool<Sqlite>,
    currency_id: i64,
) -> Result<(), DatabaseError> {
    let result = sqlx::query!("DELETE FROM currency WHERE id = ?", currency_id,)
        .execute(database)
        .await;

    let Err(e) = result else {
        return Ok(());
    };

    Err(DatabaseError::new(format!(
        "Error while trying to delete currency with id {currency_id}: {e:?}"
    )))
}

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
    let Ok(currency_id_record) = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_one(database)
    .await
    else {
        return Err(DatabaseError::new(format!(
            "Error whilst querying default currency for guild {guild_id}!"
        )));
    };

    let Some(currency_id) = currency_id_record.default_currency_id else {
        return Err(DatabaseError::new(format!(
            "Unable to find a default currency for guild {guild_id}!"
        )));
    };

    let result = sqlx::query_as!(
        CurrencyEntity,
        "SELECT id, name, emoji FROM currency WHERE id = ?",
        currency_id,
    )
    .fetch_one(database)
    .await;

    match result {
        Ok(record) => Ok(record),
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst querying default currency for guild {guild_id} with id {currency_id}: {e:?}"
        ))),
    }
}

/// Returns a vec of all currency names within the provided guild.
#[must_use]
pub async fn get_all_guild_currency_names(database: &Pool<Sqlite>, guild_id: i64) -> Vec<String> {
    let Ok(currency_names) = sqlx::query!(
        "
SELECT name
FROM currency
WHERE guild_id = ?",
        guild_id
    )
    .fetch_all(database)
    .await
    else {
        return Vec::new();
    };

    currency_names
        .into_iter()
        .map(|record| record.name)
        .collect()
}

/// Returns a vec of all owners of the provided currency.
pub async fn get_all_currency_owners(
    database: &Pool<Sqlite>,
    currency_id: i64,
) -> Result<(Vec<(String, i64)>, Vec<(String, i64)>), DatabaseError> {
    let Ok(character_names) = sqlx::query!(
        "
SELECT character.name, currency_character.amount
FROM currency_character JOIN character ON character.id = currency_character.character_id
WHERE currency_character.currency_id = ? AND currency_character.amount > 0",
        currency_id
    )
    .fetch_all(database)
    .await
    else {
        return Err(DatabaseError::new(
            "Error whilst fetching all currency holding characters...",
        ));
    };

    let Ok(wallet_names) = sqlx::query!(
        "
SELECT wallet.name, currency_wallet.amount
FROM currency_wallet JOIN wallet ON wallet.id = currency_wallet.wallet_id
WHERE currency_wallet.currency_id = ? AND currency_wallet.amount > 0",
        currency_id
    )
    .fetch_all(database)
    .await
    else {
        return Err(DatabaseError::new(
            "Error whilst fetching all currency holding wallets...",
        ));
    };

    Ok((
        character_names
            .into_iter()
            .map(|x| (x.name, x.amount))
            .collect(),
        wallet_names
            .into_iter()
            .map(|x| (x.name, x.amount))
            .collect(),
    ))
}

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

pub async fn get_total_character_count(
    database: &Pool<Sqlite>,
    guild_id: Option<i64>,
) -> Result<i64, DatabaseError> {
    if let Some(guild_id) = guild_id {
        match sqlx::query!(
            "SELECT COUNT(*) as count FROM character WHERE guild_id = ? AND is_retired = false",
            guild_id
        )
        .fetch_one(database)
        .await
        {
            Ok(record) => Ok(record.count),
            Err(e) => Err(DatabaseError::new(format!(
                "Error whilst counting characters for guild {guild_id}: {e:?}"
            ))),
        }
    } else {
        match sqlx::query!("SELECT COUNT(*) as count FROM character WHERE is_retired = false")
            .fetch_one(database)
            .await
        {
            Ok(record) => Ok(record.count),
            Err(e) => Err(DatabaseError::new(format!(
                "Error whilst counting characters: {e:?}"
            ))),
        }
    }
}

pub async fn get_total_guild_count(database: &Pool<Sqlite>) -> Result<i64, DatabaseError> {
    match sqlx::query!("SELECT COUNT(*) as count FROM guild")
        .fetch_one(database)
        .await
    {
        Ok(record) => Ok(record.count),
        Err(e) => Err(DatabaseError::new(format!(
            "Error whilst counting guilds: {e:?}"
        ))),
    }
}
