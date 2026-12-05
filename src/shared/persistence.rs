use crate::Error;
use crate::shared::emoji;
use crate::shared::errors::CommandInvocationError;
use game_data::{BASE_DATA_ID, MultiSourceGameData};
use log::warn;
use sqlx::{Pool, Sqlite};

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
