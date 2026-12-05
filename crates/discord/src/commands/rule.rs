//! `/rule`

use crate::autocompletion::autocomplete_rule;
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::errors::CommandInvocationError;
use backend::guild::rules::{FindRuleError, Rule, find_rule};
use serenity::utils::MessageBuilder;

/// Display rule
#[poise::command(slash_command, guild_only)]
pub async fn rule(
    ctx: PoiseContext<'_>,
    #[description = "Which rule?"]
    #[rename = "name"]
    #[autocomplete = "autocomplete_rule"]
    name: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let rule = find_rule(&ctx.data().database, guild_id, &name)
        .await
        .map_err(command_error)?;

    for split in split_long_messages(render_rule(&rule)) {
        if let Err(e) = ctx.say(split).await {
            let _ = ctx
                .reply(&format!("Encountered an unexpected error:\n```{}```", e))
                .await;
        }
    }

    Ok(())
}

/// An unknown name is the user's mistake, so it should not be logged.
fn command_error(error: FindRuleError) -> Error {
    match error {
        FindRuleError::NotFound { .. } => CommandInvocationError::new(error.to_string()).into(),
        FindRuleError::Database(_) => error.into(),
    }
}

fn render_rule(rule: &Rule) -> String {
    let mut builder = MessageBuilder::default();
    builder.push(format!("**{}**\n", rule.name));
    if let Some(flavor) = &rule.flavor {
        builder.push_italic_line(flavor);
        builder.push('\n');
    }

    builder.push(&rule.text);

    if let Some(example) = &rule.example {
        builder.push('\n');
        builder.quote_rest();
        builder.push(format!("**Example**: {example}"));
    }

    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error_log::should_be_logged;

    #[test]
    fn unknown_rules_are_not_logged() {
        let error = FindRuleError::NotFound {
            name: "Naps".to_string(),
        };

        assert!(!should_be_logged(&command_error(error)));
    }

    #[test]
    fn renders_name_and_text() {
        let rule = Rule {
            name: "Naps".to_string(),
            flavor: None,
            text: "Take them.".to_string(),
            example: None,
        };

        assert_eq!(render_rule(&rule), "**Naps**\nTake them.");
    }
}
