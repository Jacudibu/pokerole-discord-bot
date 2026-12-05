//! The rules a server has written down.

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
}
