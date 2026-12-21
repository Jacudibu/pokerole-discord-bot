//! Everything about a server as a whole.

pub mod rules;
pub mod settings;

use game_data::emoji::POKE_COIN;
use sqlx::{Pool, Sqlite};

/// The currency every server starts out with.
const DEFAULT_CURRENCY_NAME: &str = "Poké";

/// Registers the server if necessary and makes sure it has a default currency.
/// A server which lacks one, for example because an earlier setup failed halfway, gets it now.
/// Concurrent calls for the same server are fine.
pub async fn ensure_guild_is_set_up(
    database: &Pool<Sqlite>,
    guild_id: i64,
) -> Result<(), sqlx::Error> {
    // Nearly every call finds a server which is already set up, so check that without a write lock.
    let record = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await?;
    if record.is_some_and(|record| record.default_currency_id.is_some()) {
        return Ok(());
    }

    let mut transaction = database.begin().await?;
    // Writing first, so concurrent setups wait for each other instead of failing.
    sqlx::query!(
        "INSERT INTO guild (id) VALUES (?) ON CONFLICT (id) DO NOTHING",
        guild_id
    )
    .execute(&mut *transaction)
    .await?;
    let record = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_one(&mut *transaction)
    .await?;
    if record.default_currency_id.is_none() {
        // A server being repaired may already have the currency, just not as its default.
        sqlx::query!(
            "INSERT INTO currency (guild_id, name, emoji) VALUES (?, ?, ?) \
             ON CONFLICT (guild_id, name) DO NOTHING",
            guild_id,
            DEFAULT_CURRENCY_NAME,
            POKE_COIN
        )
        .execute(&mut *transaction)
        .await?;
        sqlx::query!(
            "UPDATE guild SET default_currency_id = \
             (SELECT id FROM currency WHERE guild_id = ? AND name = ?) \
             WHERE id = ?",
            guild_id,
            DEFAULT_CURRENCY_NAME,
            guild_id
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[derive(Debug, PartialEq)]
pub struct ServerStats {
    pub completed_quest_count: i64,
    /// Species of the active characters, ordered by species id.
    pub played_species: Vec<SpeciesCount>,
}

#[derive(Debug, PartialEq)]
pub struct SpeciesCount {
    pub species_id: i64,
    pub count: i64,
}

#[derive(Debug, PartialEq)]
pub struct NamedServer {
    pub id: i64,
    pub name: String,
}

/// The servers a user is on, as far as they have been given a name.
pub async fn named_servers_of_user(
    database: &Pool<Sqlite>,
    user_id: i64,
) -> Result<Vec<NamedServer>, sqlx::Error> {
    let records = sqlx::query!(
        "SELECT guild.id as id, guild.name as name FROM guild \
         JOIN user_in_guild ON guild.id = user_in_guild.guild_id \
         WHERE user_in_guild.user_id = ? and guild.name IS NOT NULL",
        user_id
    )
    .fetch_all(database)
    .await?;
    Ok(records
        .into_iter()
        .filter_map(|record| {
            record.name.map(|name| NamedServer {
                id: record.id,
                name,
            })
        })
        .collect())
}

/// The action log channels of all servers which have one.
pub async fn action_log_channel_ids(database: &Pool<Sqlite>) -> Result<Vec<i64>, sqlx::Error> {
    let records = sqlx::query!("SELECT action_log_channel_id FROM guild")
        .fetch_all(database)
        .await?;
    Ok(records
        .into_iter()
        .filter_map(|record| record.action_log_channel_id)
        .collect())
}

/// The action log channel of a server, if it is registered and has one.
pub async fn action_log_channel_id(
    database: &Pool<Sqlite>,
    guild_id: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT action_log_channel_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await?;
    Ok(record.and_then(|record| record.action_log_channel_id))
}

/// The role new members get, if the server is registered and has one.
pub async fn default_member_role_id(
    database: &Pool<Sqlite>,
    guild_id: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT default_member_role_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(database)
    .await?;
    Ok(record.and_then(|record| record.default_member_role_id))
}

/// How many characters are not retired, across all servers.
pub async fn active_character_count(database: &Pool<Sqlite>) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!("SELECT COUNT(*) as count FROM character WHERE is_retired = false")
        .fetch_one(database)
        .await?;
    Ok(record.count)
}

/// How many servers are registered.
pub async fn guild_count(database: &Pool<Sqlite>) -> Result<i64, sqlx::Error> {
    let record = sqlx::query!("SELECT COUNT(*) as count FROM guild")
        .fetch_one(database)
        .await?;
    Ok(record.count)
}

/// Loads the stats of a server. Retired characters are ignored.
pub async fn load_server_stats(
    database: &Pool<Sqlite>,
    guild_id: i64,
) -> Result<ServerStats, sqlx::Error> {
    let completed_quest_count = sqlx::query!(
        "SELECT COUNT(*) as count FROM quest WHERE guild_id = ? AND completion_timestamp IS NOT NULL",
        guild_id
    )
    .fetch_one(database)
    .await?
    .count;

    let played_species = sqlx::query!(
        "SELECT species_api_id, COUNT(*) as count FROM character \
         WHERE guild_id = ? AND is_retired = false \
         GROUP BY species_api_id ORDER BY species_api_id",
        guild_id
    )
    .fetch_all(database)
    .await?
    .into_iter()
    .map(|record| SpeciesCount {
        species_id: record.species_api_id,
        count: record.count,
    })
    .collect();

    Ok(ServerStats {
        completed_quest_count,
        played_species,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const OTHER_GUILD_ID: i64 = 101;
    const USER_ID: i64 = 500;

    async fn create_character(
        db: &Pool<Sqlite>,
        guild_id: i64,
        name: &str,
        species_id: i64,
        is_retired: bool,
    ) -> TestResult {
        sqlx::query!(
            "INSERT INTO character (user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id, is_retired) \
             VALUES (?, ?, ?, 0, 0, 0, ?, ?)",
            USER_ID,
            guild_id,
            name,
            species_id,
            is_retired
        )
        .execute(db)
        .await?;
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_configured_action_log_channels_are_returned(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO guild (id, action_log_channel_id) VALUES (?, 42), (?, NULL)",
            GUILD_ID,
            OTHER_GUILD_ID
        )
        .execute(&db)
        .await?;

        assert_eq!(vec![42], action_log_channel_ids(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn guild_settings_are_none_if_unset_or_unregistered(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!(
            "INSERT INTO guild (id, action_log_channel_id, default_member_role_id) VALUES (?, 42, 43), (?, NULL, NULL)",
            GUILD_ID,
            OTHER_GUILD_ID
        )
        .execute(&db)
        .await?;

        assert_eq!(Some(42), action_log_channel_id(&db, GUILD_ID).await?);
        assert_eq!(Some(43), default_member_role_id(&db, GUILD_ID).await?);
        for guild_id in [OTHER_GUILD_ID, 999] {
            assert_eq!(None, action_log_channel_id(&db, guild_id).await?);
            assert_eq!(None, default_member_role_id(&db, guild_id).await?);
        }
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn counts_servers_and_active_characters(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(&db)
            .await?;
        for guild_id in [GUILD_ID, OTHER_GUILD_ID] {
            sqlx::query!("INSERT INTO guild (id) VALUES (?)", guild_id)
                .execute(&db)
                .await?;
            sqlx::query!(
                "INSERT INTO user_in_guild (user_id, guild_id) VALUES (?, ?)",
                USER_ID,
                guild_id
            )
            .execute(&db)
            .await?;
        }
        create_character(&db, GUILD_ID, "Ash", 25, false).await?;
        create_character(&db, GUILD_ID, "Brock", 95, true).await?;
        create_character(&db, OTHER_GUILD_ID, "Red", 1, false).await?;

        assert_eq!(2, guild_count(&db).await?);
        assert_eq!(2, active_character_count(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn counts_completed_quests_and_active_species(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(&db)
            .await?;
        for guild_id in [GUILD_ID, OTHER_GUILD_ID] {
            sqlx::query!("INSERT INTO guild (id) VALUES (?)", guild_id)
                .execute(&db)
                .await?;
            sqlx::query!(
                "INSERT INTO user_in_guild (user_id, guild_id) VALUES (?, ?)",
                USER_ID,
                guild_id
            )
            .execute(&db)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, completion_timestamp, maximum_participant_count, participant_selection_mechanism) \
             VALUES (?, 1, ?, 0, 0, 1, 4, 0), (?, 2, ?, 0, 0, NULL, 4, 0)",
            GUILD_ID,
            USER_ID,
            GUILD_ID,
            USER_ID
        )
        .execute(&db)
        .await?;
        create_character(&db, GUILD_ID, "Ash", 25, false).await?;
        create_character(&db, GUILD_ID, "Gary", 25, false).await?;
        create_character(&db, GUILD_ID, "Misty", 7, false).await?;
        create_character(&db, GUILD_ID, "Brock", 95, true).await?;
        create_character(&db, OTHER_GUILD_ID, "Red", 1, false).await?;

        let result = load_server_stats(&db, GUILD_ID).await?;

        assert_eq!(
            ServerStats {
                completed_quest_count: 1,
                played_species: vec![
                    SpeciesCount {
                        species_id: 7,
                        count: 1
                    },
                    SpeciesCount {
                        species_id: 25,
                        count: 2
                    },
                ],
            },
            result
        );
        Ok(())
    }

    /// The name of the server's default currency, if it has one.
    async fn default_currency_name(
        db: &Pool<Sqlite>,
        guild_id: i64,
    ) -> sqlx::Result<Option<String>> {
        let record = sqlx::query!(
            "SELECT currency.name as name FROM guild \
             JOIN currency ON currency.id = guild.default_currency_id \
             WHERE guild.id = ?",
            guild_id
        )
        .fetch_optional(db)
        .await?;
        Ok(record.map(|record| record.name))
    }

    async fn currency_count(db: &Pool<Sqlite>, guild_id: i64) -> sqlx::Result<i64> {
        let record = sqlx::query!(
            "SELECT COUNT(*) as count FROM currency WHERE guild_id = ?",
            guild_id
        )
        .fetch_one(db)
        .await?;
        Ok(record.count)
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sets_up_a_new_server_with_a_default_currency(db: Pool<Sqlite>) -> TestResult {
        ensure_guild_is_set_up(&db, GUILD_ID).await?;

        assert_eq!(1, guild_count(&db).await?);
        assert_eq!(
            Some(DEFAULT_CURRENCY_NAME.to_string()),
            default_currency_name(&db, GUILD_ID).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn setting_up_twice_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        ensure_guild_is_set_up(&db, GUILD_ID).await?;
        ensure_guild_is_set_up(&db, GUILD_ID).await?;

        assert_eq!(1, guild_count(&db).await?);
        assert_eq!(1, currency_count(&db, GUILD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_setups_both_succeed(db: Pool<Sqlite>) -> TestResult {
        let (first, second) = tokio::join!(
            ensure_guild_is_set_up(&db, GUILD_ID),
            ensure_guild_is_set_up(&db, GUILD_ID)
        );
        first?;
        second?;

        assert_eq!(1, guild_count(&db).await?);
        assert_eq!(1, currency_count(&db, GUILD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn repairs_a_server_without_a_default_currency(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(&db)
            .await?;

        ensure_guild_is_set_up(&db, GUILD_ID).await?;

        assert_eq!(
            Some(DEFAULT_CURRENCY_NAME.to_string()),
            default_currency_name(&db, GUILD_ID).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn repairing_reuses_an_existing_default_currency(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO currency (guild_id, name, emoji) VALUES (?, ?, 'x')",
            GUILD_ID,
            DEFAULT_CURRENCY_NAME
        )
        .execute(&db)
        .await?;

        ensure_guild_is_set_up(&db, GUILD_ID).await?;

        assert_eq!(1, currency_count(&db, GUILD_ID).await?);
        assert_eq!(
            Some(DEFAULT_CURRENCY_NAME.to_string()),
            default_currency_name(&db, GUILD_ID).await?
        );
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_a_chosen_default_currency(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(&db)
            .await?;
        let currency_id = sqlx::query!(
            "INSERT INTO currency (guild_id, name, emoji) VALUES (?, 'Gold', 'x') RETURNING id",
            GUILD_ID
        )
        .fetch_one(&db)
        .await?
        .id;
        sqlx::query!(
            "UPDATE guild SET default_currency_id = ? WHERE id = ?",
            currency_id,
            GUILD_ID
        )
        .execute(&db)
        .await?;

        ensure_guild_is_set_up(&db, GUILD_ID).await?;

        assert_eq!(1, currency_count(&db, GUILD_ID).await?);
        assert_eq!(
            Some("Gold".to_string()),
            default_currency_name(&db, GUILD_ID).await?
        );
        Ok(())
    }
}
