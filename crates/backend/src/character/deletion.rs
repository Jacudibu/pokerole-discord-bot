//! Deleting characters for good, either by an admin or as a sacrifice by their player.
//! A quote says what will happen, applying it checks again.

use sqlx::{Pool, Sqlite, SqliteConnection};
use std::fmt;

/// Why a character was not deleted. Nothing has been changed in any of these cases.
#[derive(Debug)]
pub enum DeletionError {
    CharacterNotFound,
    /// Only retired characters can be deleted.
    NotRetired,
    /// Only active characters can be sacrificed.
    AlreadyRetired,
    /// Only the owner of a character may sacrifice them.
    NotYourCharacter,
    /// The character's experience has changed since the sacrifice was quoted.
    ExperienceChanged,
    /// There is nobody to give the GM experience to.
    UserNotFound {
        user_id: i64,
        guild_id: i64,
    },
    Database(sqlx::Error),
}

impl fmt::Display for DeletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeletionError::CharacterNotFound => write!(f, "character not found"),
            DeletionError::NotRetired => write!(f, "character is not retired"),
            DeletionError::AlreadyRetired => write!(f, "character is retired"),
            DeletionError::NotYourCharacter => write!(f, "character belongs to someone else"),
            DeletionError::ExperienceChanged => write!(f, "experience of the character changed"),
            DeletionError::UserNotFound { user_id, guild_id } => {
                write!(f, "user {user_id} not found in guild {guild_id}")
            }
            DeletionError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for DeletionError {}

impl From<sqlx::Error> for DeletionError {
    fn from(value: sqlx::Error) -> Self {
        DeletionError::Database(value)
    }
}

#[derive(Debug, PartialEq)]
pub struct DeletionQuote {
    /// Names of the wallets nobody else owns.
    pub abandoned_wallets: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct SacrificeQuote {
    /// What the player gets back.
    pub gm_experience: i64,
    /// Names of the wallets nobody else owns.
    pub abandoned_wallets: Vec<String>,
    experience: i64,
}

/// What is left to clean up after a character is gone.
#[derive(Debug, PartialEq)]
pub struct DeletedCharacter {
    pub name: String,
    pub post_channel_id: i64,
    pub post_message_id: i64,
    /// All wallets the character owned, on their own or with others.
    pub wallet_ids: Vec<i64>,
    /// Names of the wallets which have no owner anymore.
    pub abandoned_wallets: Vec<String>,
    /// Uncompleted quests the character was signed up for.
    pub open_quest_ids: Vec<i64>,
}

/// Fails with [DeletionError::NotRetired] if the character is still active.
pub async fn quote_deletion(
    database: &Pool<Sqlite>,
    guild_id: i64,
    character_id: i64,
) -> Result<DeletionQuote, DeletionError> {
    let mut connection = database.acquire().await?;
    let character = load_character(&mut connection, guild_id, character_id).await?;
    character.ensure_deletable()?;

    Ok(DeletionQuote {
        abandoned_wallets: solely_owned_wallets(&mut connection, character_id).await?,
    })
}

/// Deletes a retired character and everything which belongs to them.
pub async fn delete_character(
    database: &Pool<Sqlite>,
    guild_id: i64,
    character_id: i64,
) -> Result<DeletedCharacter, DeletionError> {
    // Reads before it writes, so it has to lock right away.
    let mut transaction = database.begin_with("BEGIN IMMEDIATE").await?;
    let character = load_character(&mut transaction, guild_id, character_id).await?;
    character.ensure_deletable()?;

    let deleted = remove_character(&mut transaction, character).await?;
    transaction.commit().await?;
    Ok(deleted)
}

/// Fails if the character is retired or does not belong to `user_id`.
pub async fn quote_sacrifice(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
    character_id: i64,
) -> Result<SacrificeQuote, DeletionError> {
    let mut connection = database.acquire().await?;
    let character = load_character(&mut connection, guild_id, character_id).await?;
    character.ensure_sacrificable_by(user_id)?;

    Ok(SacrificeQuote {
        gm_experience: sacrifice_reward(character.experience),
        abandoned_wallets: solely_owned_wallets(&mut connection, character_id).await?,
        experience: character.experience,
    })
}

/// Deletes an active character of the user, who gets the quoted GM experience in return.
pub async fn sacrifice_character(
    database: &Pool<Sqlite>,
    guild_id: i64,
    user_id: i64,
    character_id: i64,
    quote: &SacrificeQuote,
) -> Result<DeletedCharacter, DeletionError> {
    // Reads before it writes, so it has to lock right away.
    let mut transaction = database.begin_with("BEGIN IMMEDIATE").await?;
    let character = load_character(&mut transaction, guild_id, character_id).await?;
    character.ensure_sacrificable_by(user_id)?;
    if character.experience != quote.experience {
        return Err(DeletionError::ExperienceChanged);
    }

    let rewarded = sqlx::query!(
        "UPDATE user_in_guild SET gm_experience = gm_experience + ? \
         WHERE user_id = ? AND guild_id = ?",
        quote.gm_experience,
        user_id,
        guild_id
    )
    .execute(&mut *transaction)
    .await?;
    if rewarded.rows_affected() == 0 {
        return Err(DeletionError::UserNotFound { user_id, guild_id });
    }

    let deleted = remove_character(&mut transaction, character).await?;
    transaction.commit().await?;
    Ok(deleted)
}

/// Half of the experience a character has ever gained, rounded down.
fn sacrifice_reward(experience: i64) -> i64 {
    experience / 2
}

struct CharacterRecord {
    id: i64,
    user_id: i64,
    name: String,
    experience: i64,
    is_retired: bool,
    stat_channel_id: i64,
    stat_message_id: i64,
}

impl CharacterRecord {
    fn ensure_deletable(&self) -> Result<(), DeletionError> {
        if !self.is_retired {
            return Err(DeletionError::NotRetired);
        }
        Ok(())
    }

    fn ensure_sacrificable_by(&self, user_id: i64) -> Result<(), DeletionError> {
        if self.user_id != user_id {
            return Err(DeletionError::NotYourCharacter);
        }
        if self.is_retired {
            return Err(DeletionError::AlreadyRetired);
        }
        Ok(())
    }
}

async fn load_character(
    connection: &mut SqliteConnection,
    guild_id: i64,
    character_id: i64,
) -> Result<CharacterRecord, DeletionError> {
    sqlx::query_as!(
        CharacterRecord,
        "SELECT id, user_id, name, experience, is_retired, stat_channel_id, stat_message_id \
         FROM character WHERE id = ? AND guild_id = ?",
        character_id,
        guild_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or(DeletionError::CharacterNotFound)
}

async fn solely_owned_wallets(
    connection: &mut SqliteConnection,
    character_id: i64,
) -> Result<Vec<String>, sqlx::Error> {
    let records = sqlx::query!(
        "SELECT wallet.name FROM wallet \
         JOIN wallet_owner ON wallet_owner.wallet_id = wallet.id \
         WHERE wallet_owner.character_id = ? AND NOT EXISTS (\
                SELECT 1 FROM wallet_owner other \
                WHERE other.wallet_id = wallet.id AND other.character_id != ?) \
         ORDER BY wallet.name",
        character_id,
        character_id
    )
    .fetch_all(connection)
    .await?;
    Ok(records.into_iter().map(|x| x.name).collect())
}

/// Removes the character and all records referring to them.
/// Their money is not listed here, the database removes it together with the character.
async fn remove_character(
    connection: &mut SqliteConnection,
    character: CharacterRecord,
) -> Result<DeletedCharacter, sqlx::Error> {
    let abandoned_wallets = solely_owned_wallets(connection, character.id).await?;
    let open_quest_ids = sqlx::query!(
        "SELECT quest.channel_id FROM quest \
         JOIN quest_signup ON quest_signup.quest_id = quest.channel_id \
         WHERE quest_signup.character_id = ? AND quest.completion_timestamp IS NULL \
         ORDER BY quest.channel_id",
        character.id
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|x| x.channel_id)
    .collect();
    let wallet_ids = sqlx::query!(
        "SELECT wallet_id FROM wallet_owner WHERE character_id = ? ORDER BY wallet_id",
        character.id
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|x| x.wallet_id)
    .collect();

    sqlx::query!(
        "DELETE FROM quest_signup WHERE character_id = ?",
        character.id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM quest_completion WHERE character_id = ?",
        character.id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM wallet_owner WHERE character_id = ?",
        character.id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM character WHERE id = ?", character.id)
        .execute(&mut *connection)
        .await?;

    Ok(DeletedCharacter {
        name: character.name,
        post_channel_id: character.stat_channel_id,
        post_message_id: character.stat_message_id,
        wallet_ids,
        abandoned_wallets,
        open_quest_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const OTHER_GUILD_ID: i64 = 101;
    const USER_ID: i64 = 500;
    const OTHER_USER_ID: i64 = 600;
    const CHARACTER_ID: i64 = 400;
    const OTHER_CHARACTER_ID: i64 = 401;
    const EXPERIENCE: i64 = 251;
    const GM_EXPERIENCE: i64 = 10;

    /// Two characters of the same user. They share a wallet, an open and a completed quest,
    /// and the first one also owns a wallet alone. Both have money.
    async fn create_fixture(db: &Pool<Sqlite>, is_retired: bool) -> TestResult {
        for guild_id in [GUILD_ID, OTHER_GUILD_ID] {
            sqlx::query!("INSERT INTO guild (id) VALUES (?)", guild_id)
                .execute(db)
                .await?;
        }
        sqlx::query!("INSERT INTO user (id) VALUES (?)", USER_ID)
            .execute(db)
            .await?;
        sqlx::query!(
            "INSERT INTO user_in_guild (user_id, guild_id, gm_experience) VALUES (?, ?, ?)",
            USER_ID,
            GUILD_ID,
            GM_EXPERIENCE
        )
        .execute(db)
        .await?;
        sqlx::query!(
            "INSERT INTO currency (id, guild_id, name, emoji) VALUES (1, ?, 'Gold', ':coin:')",
            GUILD_ID
        )
        .execute(db)
        .await?;
        for (wallet_id, name) in [(1, "Shared"), (2, "Lonely")] {
            sqlx::query!(
                "INSERT INTO wallet (id, name, guild_id, bot_message_channel_id, bot_message_id, creation_timestamp) VALUES (?, ?, ?, 0, 0, 0)",
                wallet_id,
                name,
                GUILD_ID
            )
            .execute(db)
            .await?;
        }
        for (quest_id, completion) in [(10, None), (11, Some(1000))] {
            sqlx::query!(
                "INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, completion_timestamp, maximum_participant_count, participant_selection_mechanism) VALUES (?, ?, ?, 0, 0, ?, 4, 0)",
                GUILD_ID,
                quest_id,
                USER_ID,
                completion
            )
            .execute(db)
            .await?;
        }

        for (id, name) in [(CHARACTER_ID, "Ash"), (OTHER_CHARACTER_ID, "Misty")] {
            sqlx::query!(
                "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience, species_api_id, is_retired) \
                 VALUES (?, ?, ?, ?, 43, 42, ?, 25, ?)",
                id,
                USER_ID,
                GUILD_ID,
                name,
                EXPERIENCE,
                is_retired
            )
            .execute(db)
            .await?;
            sqlx::query!(
                "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, 1, 50)",
                id
            )
            .execute(db)
            .await?;
            sqlx::query!(
                "INSERT INTO wallet_owner (wallet_id, character_id) VALUES (1, ?)",
                id
            )
            .execute(db)
            .await?;
            for quest_id in [10, 11] {
                sqlx::query!(
                    "INSERT INTO quest_signup (quest_id, character_id, timestamp) VALUES (?, ?, 0)",
                    quest_id,
                    id
                )
                .execute(db)
                .await?;
            }
            sqlx::query!(
                "INSERT INTO quest_completion (quest_id, character_id) VALUES (11, ?)",
                id
            )
            .execute(db)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO wallet_owner (wallet_id, character_id) VALUES (2, ?)",
            CHARACTER_ID
        )
        .execute(db)
        .await?;
        Ok(())
    }

    /// How many records there are of a character: the character itself, money, wallet
    /// ownerships, signups and completions.
    async fn records_of(db: &Pool<Sqlite>, character_id: i64) -> Result<[i64; 5], sqlx::Error> {
        let record = sqlx::query!(
            r#"SELECT
                (SELECT COUNT(*) FROM character WHERE id = ?1) as "characters!: i64",
                (SELECT COUNT(*) FROM currency_character WHERE character_id = ?1) as "money!: i64",
                (SELECT COUNT(*) FROM wallet_owner WHERE character_id = ?1) as "wallets!: i64",
                (SELECT COUNT(*) FROM quest_signup WHERE character_id = ?1) as "signups!: i64",
                (SELECT COUNT(*) FROM quest_completion WHERE character_id = ?1) as "completions!: i64""#,
            character_id
        )
        .fetch_one(db)
        .await?;
        Ok([
            record.characters,
            record.money,
            record.wallets,
            record.signups,
            record.completions,
        ])
    }

    const UNTOUCHED: [i64; 5] = [1, 1, 2, 2, 1];

    async fn gm_experience(db: &Pool<Sqlite>) -> Result<i64, sqlx::Error> {
        Ok(sqlx::query!(
            "SELECT gm_experience FROM user_in_guild WHERE user_id = ? AND guild_id = ?",
            USER_ID,
            GUILD_ID
        )
        .fetch_one(db)
        .await?
        .gm_experience)
    }

    fn deleted_ash() -> DeletedCharacter {
        DeletedCharacter {
            name: "Ash".into(),
            post_channel_id: 42,
            post_message_id: 43,
            wallet_ids: vec![1, 2],
            abandoned_wallets: vec!["Lonely".into()],
            open_quest_ids: vec![10],
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn deletes_a_retired_character_and_nobody_else(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, true).await?;

        let quote = quote_deletion(&db, GUILD_ID, CHARACTER_ID).await?;
        assert_eq!(vec!["Lonely".to_string()], quote.abandoned_wallets);
        let deleted = delete_character(&db, GUILD_ID, CHARACTER_ID).await?;

        assert_eq!(deleted_ash(), deleted);
        assert_eq!([0; 5], records_of(&db, CHARACTER_ID).await?);
        assert_eq!([1, 1, 1, 2, 1], records_of(&db, OTHER_CHARACTER_ID).await?);
        assert_eq!(GM_EXPERIENCE, gm_experience(&db).await?);
        let wallets = sqlx::query!("SELECT COUNT(*) as count FROM wallet")
            .fetch_one(&db)
            .await?;
        assert_eq!(2, wallets.count);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn active_characters_cannot_be_deleted(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;

        let quote = quote_deletion(&db, GUILD_ID, CHARACTER_ID).await;
        assert!(matches!(quote, Err(DeletionError::NotRetired)));
        let result = delete_character(&db, GUILD_ID, CHARACTER_ID).await;
        assert!(matches!(result, Err(DeletionError::NotRetired)));

        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn characters_of_other_servers_are_not_found(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, true).await?;

        let result = delete_character(&db, OTHER_GUILD_ID, CHARACTER_ID).await;

        assert!(matches!(result, Err(DeletionError::CharacterNotFound)));
        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sacrificing_returns_half_of_the_experience(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;

        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;
        assert_eq!(125, quote.gm_experience);
        assert_eq!(vec!["Lonely".to_string()], quote.abandoned_wallets);
        let deleted = sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote).await?;

        assert_eq!(deleted_ash(), deleted);
        assert_eq!([0; 5], records_of(&db, CHARACTER_ID).await?);
        assert_eq!([1, 1, 1, 2, 1], records_of(&db, OTHER_CHARACTER_ID).await?);
        assert_eq!(GM_EXPERIENCE + 125, gm_experience(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_sacrifices_are_only_rewarded_once(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;
        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;

        let (first, second) = tokio::join!(
            sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote),
            sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote),
        );

        let (succeeded, failed): (Vec<_>, Vec<_>) =
            [first, second].into_iter().partition(Result::is_ok);
        assert_eq!(1, succeeded.len());
        assert!(matches!(
            failed.as_slice(),
            [Err(DeletionError::CharacterNotFound)]
        ));
        assert_eq!(GM_EXPERIENCE + 125, gm_experience(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn someone_elses_character_cannot_be_sacrificed(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;
        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;

        let other_quote = quote_sacrifice(&db, GUILD_ID, OTHER_USER_ID, CHARACTER_ID).await;
        assert!(matches!(other_quote, Err(DeletionError::NotYourCharacter)));
        let result = sacrifice_character(&db, GUILD_ID, OTHER_USER_ID, CHARACTER_ID, &quote).await;
        assert!(matches!(result, Err(DeletionError::NotYourCharacter)));

        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        assert_eq!(GM_EXPERIENCE, gm_experience(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn retired_characters_cannot_be_sacrificed(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;
        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;
        sqlx::query!("UPDATE character SET is_retired = true")
            .execute(&db)
            .await?;

        let new_quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await;
        assert!(matches!(new_quote, Err(DeletionError::AlreadyRetired)));
        let result = sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote).await;
        assert!(matches!(result, Err(DeletionError::AlreadyRetired)));

        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        assert_eq!(GM_EXPERIENCE, gm_experience(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sacrifice_fails_if_the_experience_changed(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db, false).await?;
        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;
        sqlx::query!("UPDATE character SET experience = experience + 100")
            .execute(&db)
            .await?;

        let result = sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote).await;

        assert!(matches!(result, Err(DeletionError::ExperienceChanged)));
        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        assert_eq!(GM_EXPERIENCE, gm_experience(&db).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn sacrifice_without_a_registered_user_keeps_the_character(
        db: Pool<Sqlite>,
    ) -> TestResult {
        create_fixture(&db, false).await?;
        let quote = quote_sacrifice(&db, GUILD_ID, USER_ID, CHARACTER_ID).await?;
        sqlx::query!("DELETE FROM user_in_guild")
            .execute(&db)
            .await?;

        let result = sacrifice_character(&db, GUILD_ID, USER_ID, CHARACTER_ID, &quote).await;

        assert!(matches!(result, Err(DeletionError::UserNotFound { .. })));
        assert_eq!(UNTOUCHED, records_of(&db, CHARACTER_ID).await?);
        Ok(())
    }
}
