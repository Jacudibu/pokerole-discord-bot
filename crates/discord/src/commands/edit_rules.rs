//! `/edit_rules`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{autocomplete_rule, autocomplete_server_name};
use crate::{Error, PoiseContext};
use backend::errors::CommandInvocationError;
use backend::guild::rules::{
    CloneRulesError, DeleteRuleError, Rule, clone_rules, delete_rule, save_rule, validate_rule,
};
use poise::CreateReply;

/// Edit this server's rules.
#[poise::command(
    slash_command,
    guild_only,
    subcommands("create_or_update", "delete", "clone"),
    subcommand_required,
    default_member_permissions = "ADMINISTRATOR",
    required_permissions = "ADMINISTRATOR"
)]
pub async fn edit_rules(_: PoiseContext<'_>) -> Result<(), Error> {
    Ok(())
}

/// Create a new rule or update an existing one with the same name. Use \n for linebreaks.
#[poise::command(slash_command)]
async fn create_or_update(
    ctx: PoiseContext<'_>,
    #[description = "How should we call it?"] name: String,
    #[description = "What does the rule say?"] text: String,
    #[description = "A little flavor text for the rule?"] flavor: Option<String>,
    #[description = "Got an example?"] example: Option<String>,
) -> Result<(), Error> {
    let mut rule = Rule {
        name,
        flavor,
        text,
        example,
    };
    validate_rule(&rule).map_err(|e| CommandInvocationError::new(e.to_string()))?;
    rule.text = with_linebreaks(&rule.text);
    rule.flavor = rule.flavor.as_deref().map(with_linebreaks);
    rule.example = rule.example.as_deref().map(with_linebreaks);

    save_rule(&ctx.data().database, guild_id(&ctx), &rule).await?;

    reply(&ctx, "Rule was created (or updated)!").await?;
    log_action(
        &ActionType::RuleUpdate,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Created (or updated) a rule named {}", rule.name),
    )
    .await;
    Ok(())
}

/// Delete an existing rule.
#[poise::command(slash_command)]
async fn delete(
    ctx: PoiseContext<'_>,
    #[description = "Which rule?"]
    #[autocomplete = "autocomplete_rule"]
    name: String,
) -> Result<(), Error> {
    delete_rule(&ctx.data().database, guild_id(&ctx), &name)
        .await
        .map_err(delete_error)?;

    reply(&ctx, "Rule was deleted!").await?;
    log_action(
        &ActionType::RuleDelete,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Deleted a rule named {name}"),
    )
    .await;
    Ok(())
}

/// Clone all rules from a different server. You need to own a character on the server to do this.
#[poise::command(slash_command)]
async fn clone(
    ctx: PoiseContext<'_>,
    #[description = "Which server?"]
    #[autocomplete = "autocomplete_server_name"]
    server_name: String,
) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let source = clone_rules(&ctx.data().database, user_id, &server_name, guild_id(&ctx))
        .await
        .map_err(clone_error)?;

    reply(
        &ctx,
        format!("Selected server {:?} with id {}", source.name, source.id),
    )
    .await?;
    log_action(
        &ActionType::RuleClone,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Cloned the rules from {:?}", source.name),
    )
    .await;
    Ok(())
}

/// Only database failures are logged, an unknown rule is the user's mistake.
fn delete_error(error: DeleteRuleError) -> Error {
    match error {
        DeleteRuleError::Database(_) => error.into(),
        DeleteRuleError::NotFound { .. } => CommandInvocationError::new(error.to_string()).into(),
    }
}

/// Only database failures are logged, the rest are the user's mistakes.
fn clone_error(error: CloneRulesError) -> Error {
    match error {
        CloneRulesError::Database(_) => error.into(),
        CloneRulesError::UnknownServer { .. } | CloneRulesError::ServerAlreadyHasRules => {
            CommandInvocationError::new(error.to_string()).into()
        }
    }
}

fn guild_id(ctx: &PoiseContext<'_>) -> i64 {
    ctx.guild_id().expect("Command is guild_only").get() as i64
}

async fn reply(ctx: &PoiseContext<'_>, content: impl Into<String>) -> Result<(), Error> {
    ctx.send(CreateReply::default().content(content).ephemeral(true))
        .await?;
    Ok(())
}

/// Slash command inputs are single lines, so users type `\n` instead.
fn with_linebreaks(input: &str) -> String {
    input.replace("\\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_linebreaks_are_replaced() {
        assert_eq!("a\nb", with_linebreaks("a\\nb"));
    }
}
