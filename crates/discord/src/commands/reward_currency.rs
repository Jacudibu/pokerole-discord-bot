use super::reward_followup::join_names;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{autocomplete_character_name, autocomplete_currency_name};
use crate::character_post::update_character_post_with_poise_context;
use crate::lookups::{parse_character_names, parse_variadic_args, send_error};
use backend::character::CharacterRef;
use backend::errors::CommandInvocationError;
use backend::money::reward::{self, CurrencyReward, CurrencySelection, RewardCurrencyError};
use pokerole_discord_bot::{Error, PoiseContext};

/// Reward players with a currency of your choosing.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_currency(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    amount: i16,
    #[autocomplete = "autocomplete_character_name"] character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let names = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );
    execute_reward(&ctx, CurrencySelection::Named(currency), amount, names).await
}

/// Shared by `/reward_currency` and `/reward_money`.
pub async fn execute_reward(
    ctx: &PoiseContext<'_>,
    currency: CurrencySelection,
    amount: i16,
    names: Vec<String>,
) -> Result<(), Error> {
    ctx.defer().await?;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = match parse_character_names(ctx, guild_id, &names).await {
        Ok(characters) => characters,
        Err(error) => return send_error(ctx, &error).await,
    };
    let targets = characters
        .iter()
        .map(|x| CharacterRef {
            id: x.id,
            name: x.name.clone(),
        })
        .collect();

    let reward = reward::reward_currency(
        &ctx.data().database,
        guild_id as i64,
        currency,
        targets,
        amount as i64,
    )
    .await
    .map_err(into_command_error)?;

    let message = render_reward(&reward);
    log_action(
        &ActionType::Reward,
        LogActionArguments::triggered_by_user(ctx),
        &message,
    )
    .await;

    // The money has been given, so a failed reply must not skip the post updates.
    let reply_result = ctx.reply(message).await.map(|_| ());
    for character in &characters {
        update_character_post_with_poise_context(ctx, character.id).await;
    }
    reply_result?;
    Ok(())
}

fn render_reward(reward: &CurrencyReward) -> String {
    format!(
        "{} received {} {}{}!",
        join_names(reward.character_names.iter().map(String::as_str)),
        reward.amount,
        reward.currency_emoji,
        reward.currency_name,
    )
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: RewardCurrencyError) -> Error {
    match error {
        RewardCurrencyError::Currency(e) => e.into(),
        RewardCurrencyError::CharacterNotFound { character_name } => {
            CommandInvocationError::new(format!(
                "Unable to find a character named {character_name}. Nothing has been rewarded.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
            ))
            .should_be_logged()
            .into()
        }
        RewardCurrencyError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_reward() {
        let reward = CurrencyReward {
            currency_name: "Gold".into(),
            currency_emoji: ":coin:".into(),
            amount: 50,
            character_names: vec!["Ash".into(), "Misty".into()],
        };

        assert_eq!("Ash, Misty received 50 :coin:Gold!", render_reward(&reward));
    }

    #[test]
    fn renders_character_not_found() {
        let error = into_command_error(RewardCurrencyError::CharacterNotFound {
            character_name: "Ash".into(),
        });

        assert!(
            error
                .to_string()
                .starts_with("Unable to find a character named Ash.")
        );
    }
}
