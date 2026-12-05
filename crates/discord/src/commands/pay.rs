use super::wallet_post::update_wallet_post;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{
    autocomplete_currency_name, autocomplete_owned_character_name, autocomplete_wallet_name,
};
use crate::character_post::update_character_post_with_poise_context;
use crate::lookups::{find_character, find_wallet};
use backend::errors::ValidationError;
use backend::money::wallet::{self, PayError, PayRequest, Payment};
use pokerole_discord_bot::{Error, PoiseContext};

/// Pay money to a wallet.
#[poise::command(slash_command, guild_only)]
pub async fn pay(
    ctx: PoiseContext<'_>,
    #[description = "Who's paying?"]
    #[autocomplete = "autocomplete_owned_character_name"]
    character: String,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    #[min = 1_u32] amount: u32,
    #[description = "What's the wallet's name?"]
    #[autocomplete = "autocomplete_wallet_name"]
    wallet: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;
    let wallet = find_wallet(ctx.data(), guild_id, &wallet).await?;
    ctx.defer().await?;

    let user_id = ctx.author().id.get() as i64;
    let request = PayRequest {
        guild_id: guild_id as i64,
        wallet_id: wallet.id,
        wallet_name: wallet.name,
        character_id: character.id,
        character_user_id: character.user_id as i64,
        character_name: character.name,
        currency_name: currency,
        amount: amount as i64,
    };

    let payment = wallet::pay(&ctx.data().database, user_id, request)
        .await
        .map_err(into_command_error)?;
    let message = render_payment(&payment);

    // The money has moved, so a failed reply must not skip the log entry or the post updates.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action(
        &ActionType::WalletPayment,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(&ctx, character.id).await;
    update_wallet_post(&ctx, wallet.id).await;
    reply_result?;
    Ok(())
}

fn render_payment(payment: &Payment) -> String {
    format!(
        "***{}** paid {} {} to **{}***!",
        payment.character_name, payment.amount, payment.currency_emoji, payment.wallet_name
    )
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: PayError) -> Error {
    match error {
        PayError::NotYourCharacter { character_name } => ValidationError::new(format!(
            "You don't seem to own a character named {character_name} on this server."
        ))
        .into(),
        PayError::InsufficientFunds {
            character_name,
            currency_emoji,
            requested,
            available,
        } => ValidationError::new(format!(
            "**Unable to pay {requested} {currency_emoji}.**\n*{character_name} only owns {available} {currency_emoji}.*"
        ))
        .into(),
        PayError::Currency(e) => e.into(),
        PayError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_payment() {
        let payment = Payment {
            wallet_name: "Team".into(),
            character_name: "Ash".into(),
            currency_emoji: ":coin:".into(),
            amount: 300,
        };

        assert_eq!(
            "***Ash** paid 300 :coin: to **Team***!",
            render_payment(&payment)
        );
    }

    #[test]
    fn renders_not_your_character() {
        let error = into_command_error(PayError::NotYourCharacter {
            character_name: "Ash".into(),
        });

        assert_eq!(
            "You don't seem to own a character named Ash on this server.",
            error.to_string()
        );
    }

    #[test]
    fn renders_insufficient_funds() {
        let error = into_command_error(PayError::InsufficientFunds {
            character_name: "Ash".into(),
            currency_emoji: ":coin:".into(),
            requested: 5,
            available: 3,
        });

        assert_eq!(
            "**Unable to pay 5 :coin:.**\n*Ash only owns 3 :coin:.*",
            error.to_string()
        );
    }
}
