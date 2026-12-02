use crate::character::CharacterRef;
use crate::errors::DatabaseError;
use crate::money::currency;
use sqlx::{Pool, Sqlite};
use std::fmt;

/// Which currency of the guild is rewarded.
#[derive(Debug, Clone, PartialEq)]
pub enum CurrencySelection {
    Named(String),
    GuildDefault,
}

#[derive(Debug, PartialEq)]
pub struct CurrencyReward {
    pub currency_name: String,
    pub currency_emoji: String,
    pub amount: i64,
    pub character_names: Vec<String>,
}

/// Describes why nothing was rewarded. Nothing has been changed in any of these cases,
/// except possibly for [RewardCurrencyError::Database] if the commit itself failed.
#[derive(Debug)]
pub enum RewardCurrencyError {
    /// The currency could not be found or looked up.
    Currency(DatabaseError),
    CharacterNotFound {
        character_name: String,
    },
    Database(sqlx::Error),
}

impl fmt::Display for RewardCurrencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RewardCurrencyError::Currency(e) => write!(f, "{e}"),
            RewardCurrencyError::CharacterNotFound { character_name } => {
                write!(f, "character {character_name} not found")
            }
            RewardCurrencyError::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for RewardCurrencyError {}

impl From<DatabaseError> for RewardCurrencyError {
    fn from(value: DatabaseError) -> Self {
        RewardCurrencyError::Currency(value)
    }
}

impl From<sqlx::Error> for RewardCurrencyError {
    fn from(value: sqlx::Error) -> Self {
        RewardCurrencyError::Database(value)
    }
}

/// Adds money to the wallets of all of the characters. The amount can be negative.
/// Either all of it happens or nothing does.
pub async fn reward_currency(
    database: &Pool<Sqlite>,
    guild_id: i64,
    currency: CurrencySelection,
    characters: Vec<CharacterRef>,
    amount: i64,
) -> Result<CurrencyReward, RewardCurrencyError> {
    let currency = match currency {
        CurrencySelection::Named(name) => currency::get_currency(database, guild_id, &name).await?,
        CurrencySelection::GuildDefault => {
            currency::get_guild_default_currency(database, guild_id).await?
        }
    };

    let mut transaction = database.begin().await?;
    let mut character_names = Vec::with_capacity(characters.len());
    for character in characters {
        // Adding in the statement itself keeps concurrent rewards from overwriting each other.
        // Starting the transaction with a write (instead of a read, which would be followed by a
        // write) keeps concurrent rewards from failing with a stale snapshot.
        // Selecting from the character table means nothing happens if the character is gone.
        let rewarded = sqlx::query!(
            "
INSERT INTO currency_character (character_id, currency_id, amount)
SELECT id, ?, ? FROM character WHERE id = ?
ON CONFLICT DO UPDATE SET amount = amount + excluded.amount",
            currency.id,
            amount,
            character.id
        )
        .execute(&mut *transaction)
        .await?;
        if rewarded.rows_affected() == 0 {
            return Err(RewardCurrencyError::CharacterNotFound {
                character_name: character.name,
            });
        }
        character_names.push(character.name);
    }
    transaction.commit().await?;

    Ok(CurrencyReward {
        currency_name: currency.name,
        currency_emoji: currency.emoji,
        amount,
        character_names,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const GUILD_ID: i64 = 100;
    const GOLD_ID: i64 = 200;
    const GEMS_ID: i64 = 201;
    const ASH_ID: i64 = 300;
    const MISTY_ID: i64 = 301;
    const ASH_GOLD: i64 = 1000;

    // These fixtures don't use `database_mocks`, which depends on the game data.
    async fn create_fixture(db: &Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (?)", GUILD_ID)
            .execute(db)
            .await?;
        for (id, name, emoji) in [(GOLD_ID, "Gold", ":coin:"), (GEMS_ID, "Gems", ":gem:")] {
            sqlx::query!(
                "INSERT INTO currency (id, guild_id, name, emoji) VALUES (?, ?, ?, ?)",
                id,
                GUILD_ID,
                name,
                emoji
            )
            .execute(db)
            .await?;
        }
        sqlx::query!(
            "UPDATE guild SET default_currency_id = ? WHERE id = ?",
            GOLD_ID,
            GUILD_ID
        )
        .execute(db)
        .await?;
        for (id, name) in [(ASH_ID, "Ash"), (MISTY_ID, "Misty")] {
            sqlx::query!(
                "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, experience) VALUES (?, 500, ?, ?, 0, 0, 0)",
                id,
                GUILD_ID,
                name
            )
            .execute(db)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
            ASH_ID,
            GOLD_ID,
            ASH_GOLD
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn character(id: i64, name: &str) -> CharacterRef {
        CharacterRef {
            id,
            name: name.into(),
        }
    }

    fn gold() -> CurrencySelection {
        CurrencySelection::Named("Gold".into())
    }

    async fn balance(
        db: &Pool<Sqlite>,
        character_id: i64,
        currency_id: i64,
    ) -> Result<i64, sqlx::Error> {
        Ok(sqlx::query!(
            "SELECT amount FROM currency_character WHERE character_id = ? AND currency_id = ?",
            character_id,
            currency_id
        )
        .fetch_optional(db)
        .await?
        .map_or(0, |x| x.amount))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn adds_to_existing_and_new_balances(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let characters = vec![character(ASH_ID, "Ash"), character(MISTY_ID, "Misty")];

        let reward = reward_currency(&db, GUILD_ID, gold(), characters, 50).await?;

        assert_eq!(
            CurrencyReward {
                currency_name: "Gold".into(),
                currency_emoji: ":coin:".into(),
                amount: 50,
                character_names: vec!["Ash".into(), "Misty".into()],
            },
            reward
        );
        assert_eq!(ASH_GOLD + 50, balance(&db, ASH_ID, GOLD_ID).await?);
        assert_eq!(50, balance(&db, MISTY_ID, GOLD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn currency_names_are_matched_case_insensitively(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let currency = CurrencySelection::Named("gems".into());

        let reward =
            reward_currency(&db, GUILD_ID, currency, vec![character(ASH_ID, "Ash")], 5).await?;

        assert_eq!("Gems", reward.currency_name);
        assert_eq!(5, balance(&db, ASH_ID, GEMS_ID).await?);
        assert_eq!(ASH_GOLD, balance(&db, ASH_ID, GOLD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn guild_default_rewards_the_default_currency(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let reward = reward_currency(
            &db,
            GUILD_ID,
            CurrencySelection::GuildDefault,
            vec![character(ASH_ID, "Ash")],
            25,
        )
        .await?;

        assert_eq!("Gold", reward.currency_name);
        assert_eq!(ASH_GOLD + 25, balance(&db, ASH_ID, GOLD_ID).await?);
        assert_eq!(0, balance(&db, ASH_ID, GEMS_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn negative_amounts_remove_money(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        reward_currency(&db, GUILD_ID, gold(), vec![character(ASH_ID, "Ash")], -300).await?;

        assert_eq!(ASH_GOLD - 300, balance(&db, ASH_ID, GOLD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn concurrent_rewards_are_all_applied(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;

        let (first, second) = tokio::join!(
            reward_currency(&db, GUILD_ID, gold(), vec![character(ASH_ID, "Ash")], 3),
            reward_currency(&db, GUILD_ID, gold(), vec![character(ASH_ID, "Ash")], 4),
        );
        first?;
        second?;

        assert_eq!(ASH_GOLD + 7, balance(&db, ASH_ID, GOLD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn missing_character_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let characters = vec![character(MISTY_ID, "Misty"), character(999, "Nobody")];

        let result = reward_currency(&db, GUILD_ID, gold(), characters, 50).await;

        assert!(matches!(
            result,
            Err(RewardCurrencyError::CharacterNotFound { character_name }) if character_name == "Nobody"
        ));
        assert_eq!(0, balance(&db, MISTY_ID, GOLD_ID).await?);
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn unknown_currency_changes_nothing(db: Pool<Sqlite>) -> TestResult {
        create_fixture(&db).await?;
        let currency = CurrencySelection::Named("Doubloons".into());

        let result =
            reward_currency(&db, GUILD_ID, currency, vec![character(ASH_ID, "Ash")], 50).await;

        assert!(matches!(result, Err(RewardCurrencyError::Currency(_))));
        assert_eq!(ASH_GOLD, balance(&db, ASH_ID, GOLD_ID).await?);
        Ok(())
    }
}
