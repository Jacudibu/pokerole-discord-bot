//! The rules a server has written down.

use crate::guild::{NamedServer, named_servers_of_user};
use sqlx::{Pool, Sqlite};
use std::fmt;

#[derive(Debug, PartialEq)]
pub struct Rule {
    pub name: String,
    pub flavor: Option<String>,
    pub text: String,
    pub example: Option<String>,
}

#[derive(Debug)]
pub enum FindRuleError {
    NotFound { name: String },
    Database(sqlx::Error),
}

impl fmt::Display for FindRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { name } => write!(
                f,
                "Unable to find a rule named **{name}** on this server, sorry!"
            ),
            Self::Database(error) => write!(f, "Unable to load the rule: {error}"),
        }
    }
}

impl std::error::Error for FindRuleError {}

impl From<sqlx::Error> for FindRuleError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

const MAX_NAME_LENGTH: usize = 100;
const MAX_TEXT_LENGTH: usize = 6000;

#[derive(Debug)]
pub enum SaveRuleError {
    TooLong { field: &'static str },
    Database(sqlx::Error),
}

impl fmt::Display for SaveRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { field } => {
                write!(f, "Input Validation Error for {field}: Too long.")
            }
            Self::Database(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SaveRuleError {}

/// Checks the lengths of a rule as the user has entered it.
pub fn validate_rule(rule: &Rule) -> Result<(), SaveRuleError> {
    let fields = [
        ("name", Some(&rule.name), MAX_NAME_LENGTH),
        ("text", Some(&rule.text), MAX_TEXT_LENGTH),
        ("flavor", rule.flavor.as_ref(), MAX_TEXT_LENGTH),
        ("example", rule.example.as_ref(), MAX_TEXT_LENGTH),
    ];
    for (field, content, max_length) in fields {
        if content.is_some_and(|content| content.len() > max_length) {
            return Err(SaveRuleError::TooLong { field });
        }
    }
    Ok(())
}

/// Creates a rule, or replaces the one with the same name.
pub async fn save_rule(
    database: &Pool<Sqlite>,
    guild_id: i64,
    rule: &Rule,
) -> Result<(), SaveRuleError> {
    sqlx::query!(
        "INSERT INTO guild_rules (guild_id, name, text, flavor, example) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT (guild_id, name) DO UPDATE SET (text, flavor, example) = (excluded.text, excluded.flavor, excluded.example)",
        guild_id,
        rule.name,
        rule.text,
        rule.flavor,
        rule.example
    )
    .execute(database)
    .await
    .map_err(SaveRuleError::Database)?;
    Ok(())
}

#[derive(Debug)]
pub enum DeleteRuleError {
    NotFound { name: String },
    Database(sqlx::Error),
}

impl fmt::Display for DeleteRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { name } => write!(
                f,
                "Unable to find a rule named **{name}** on this server, sorry!"
            ),
            Self::Database(error) => write!(f, "Unable to delete the rule: {error}"),
        }
    }
}

impl std::error::Error for DeleteRuleError {}

impl From<sqlx::Error> for DeleteRuleError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

pub async fn delete_rule(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
) -> Result<(), DeleteRuleError> {
    let result = sqlx::query!(
        "DELETE FROM guild_rules WHERE guild_id = ? AND name = ?",
        guild_id,
        name
    )
    .execute(database)
    .await?;
    if result.rows_affected() == 0 {
        return Err(DeleteRuleError::NotFound {
            name: name.to_string(),
        });
    }
    Ok(())
}

#[derive(Debug)]
pub enum CloneRulesError {
    UnknownServer { name: String },
    ServerAlreadyHasRules,
    Database(sqlx::Error),
}

impl fmt::Display for CloneRulesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownServer { name } => write!(
                f,
                "Unable to find a server named {name}. You need to own at least one character on it, and the server has to be set up with a server name."
            ),
            Self::ServerAlreadyHasRules => f.write_str(
                "You can only clone rules from another server when your own server has no rules set up!",
            ),
            Self::Database(error) => write!(f, "Unable to clone the rules: {error}"),
        }
    }
}

impl std::error::Error for CloneRulesError {}

impl From<sqlx::Error> for CloneRulesError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// Copies all rules of a server the user is on to a server which has none.
/// Returns the server the rules were taken from.
pub async fn clone_rules(
    database: &Pool<Sqlite>,
    user_id: i64,
    source_name: &str,
    target_guild_id: i64,
) -> Result<NamedServer, CloneRulesError> {
    let lowercase_name = source_name.to_lowercase();
    let source = named_servers_of_user(database, user_id)
        .await?
        .into_iter()
        .find(|server| server.name.to_lowercase() == lowercase_name)
        .ok_or_else(|| CloneRulesError::UnknownServer {
            name: source_name.to_string(),
        })?;

    let mut transaction = database.begin().await?;
    let existing = sqlx::query!(
        "SELECT COUNT(*) as count FROM guild_rules WHERE guild_id = ?",
        target_guild_id
    )
    .fetch_one(&mut *transaction)
    .await?;
    if existing.count > 0 {
        return Err(CloneRulesError::ServerAlreadyHasRules);
    }

    sqlx::query!(
        "INSERT INTO guild_rules (guild_id, name, text, flavor, example) \
         SELECT ?, name, text, flavor, example FROM guild_rules WHERE guild_id = ?",
        target_guild_id,
        source.id
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    Ok(source)
}

pub async fn find_rule(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
) -> Result<Rule, FindRuleError> {
    let rule = sqlx::query_as!(
        Rule,
        "SELECT name, text, flavor, example FROM guild_rules WHERE guild_id = ? AND name = ?",
        guild_id,
        name,
    )
    .fetch_optional(database)
    .await?;

    rule.ok_or_else(|| FindRuleError::NotFound {
        name: name.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    #[sqlx::test(migrations = "../../migrations")]
    async fn finds_only_rules_of_the_server(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1), (2)")
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO guild_rules (guild_id, name, text) VALUES (1, 'Naps', 'Take them.')"
        )
        .execute(&db)
        .await?;

        assert_eq!(
            Rule {
                name: "Naps".to_string(),
                flavor: None,
                text: "Take them.".to_string(),
                example: None,
            },
            find_rule(&db, 1, "Naps").await?
        );
        assert!(matches!(
            find_rule(&db, 2, "Naps").await,
            Err(FindRuleError::NotFound { .. })
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn saving_replaces_and_deleting_removes(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;
        let mut rule = Rule {
            name: "Naps".to_string(),
            flavor: None,
            text: "Take them.".to_string(),
            example: None,
        };

        save_rule(&db, 1, &rule).await?;
        rule.text = "Take many.".to_string();
        save_rule(&db, 1, &rule).await?;
        assert_eq!(rule, find_rule(&db, 1, "Naps").await?);

        delete_rule(&db, 1, "Naps").await?;
        assert!(find_rule(&db, 1, "Naps").await.is_err());
        assert!(matches!(
            delete_rule(&db, 1, "Naps").await,
            Err(DeleteRuleError::NotFound { .. })
        ));
        Ok(())
    }

    #[test]
    fn too_long_fields_are_named() {
        let rule = Rule {
            name: "Naps".to_string(),
            flavor: Some("a".repeat(MAX_TEXT_LENGTH + 1)),
            text: "Take them.".to_string(),
            example: None,
        };

        assert!(matches!(
            validate_rule(&rule),
            Err(SaveRuleError::TooLong { field: "flavor" })
        ));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn clones_only_into_a_server_without_rules(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO user (id) VALUES (9)")
            .execute(&db)
            .await?;
        sqlx::query!("INSERT INTO guild (id, name) VALUES (1, 'Source'), (2, NULL)")
            .execute(&db)
            .await?;
        sqlx::query!("INSERT INTO user_in_guild (user_id, guild_id) VALUES (9, 1)")
            .execute(&db)
            .await?;
        sqlx::query!(
            "INSERT INTO guild_rules (guild_id, name, text) VALUES (1, 'Naps', 'Take them.')"
        )
        .execute(&db)
        .await?;

        assert!(matches!(
            clone_rules(&db, 8, "Source", 2).await,
            Err(CloneRulesError::UnknownServer { .. })
        ));

        let source = clone_rules(&db, 9, "source", 2).await?;
        assert_eq!("Source", source.name);
        assert_eq!("Take them.", find_rule(&db, 2, "Naps").await?.text);

        assert!(matches!(
            clone_rules(&db, 9, "Source", 2).await,
            Err(CloneRulesError::ServerAlreadyHasRules)
        ));
        Ok(())
    }
}
