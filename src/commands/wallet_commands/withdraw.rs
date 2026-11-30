use crate::backend::wallet::{self, Actor, WithdrawError, WithdrawRequest, Withdrawal};
use crate::commands::autocompletion::{
    autocomplete_character_name, autocomplete_currency_name, autocomplete_wallet_name,
};
use crate::commands::wallet_commands::update_wallet_post;
use crate::commands::{Error, find_character, find_wallet, is_user_admin_or_gm};
use crate::shared::PoiseContext;
use crate::shared::action_log::{ActionType, LogActionArguments, log_action_or_warn};
use crate::shared::character::update_character_post_with_poise_context;
use crate::shared::errors::ValidationError;

/// Withdraw money from a wallet one of your character owns.
#[poise::command(slash_command, guild_only)]
pub async fn withdraw(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    #[min = 1_u32] amount: u32,
    #[description = "What's the wallet's name?"]
    #[autocomplete = "autocomplete_wallet_name"]
    wallet: String,
    #[description = "To whom?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;
    let wallet = find_wallet(ctx.data(), guild_id, &wallet).await?;
    ctx.defer().await?;

    let member = ctx
        .author_member()
        .await
        .expect("author_member should be set within guild context.");
    let actor = Actor {
        user_id: ctx.author().id.get() as i64,
        is_gm: is_user_admin_or_gm(member),
    };
    let request = WithdrawRequest {
        guild_id: guild_id as i64,
        wallet_id: wallet.id,
        wallet_name: wallet.name,
        character_id: character.id,
        character_name: character.name,
        currency_name: currency,
        amount: amount as i64,
    };

    let withdrawal = wallet::withdraw(&ctx.data().database, actor, request)
        .await
        .map_err(into_command_error)?;
    let message = render_withdrawal(&withdrawal);

    // The money has moved, so a failed reply must not skip the log entry or the post updates.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action_or_warn(
        &ActionType::WalletWithdrawal,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(&ctx, character.id).await;
    update_wallet_post(&ctx, wallet.id).await;
    reply_result?;
    Ok(())
}

fn render_withdrawal(withdrawal: &Withdrawal) -> String {
    format!(
        "***{}** has withdrawn {} {} from **{}***!",
        withdrawal.character_name,
        withdrawal.amount,
        withdrawal.currency_emoji,
        withdrawal.wallet_name
    )
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: WithdrawError) -> Error {
    match error {
        WithdrawError::NotAllowed => ValidationError::new(
            "Only wallet owners, GMs and Admins can withdraw money from wallet wallets.",
        )
        .into(),
        WithdrawError::OwnershipCheckFailed(_) => ValidationError::new(
            "Was unable to validate whether you are allowed to access this wallet. Please try again.",
        )
        .into(),
        WithdrawError::InsufficientFunds {
            wallet_name,
            currency_emoji,
            requested,
            available,
        } => ValidationError::new(format!(
            "**Unable to pay {requested} {currency_emoji}.**\n*{wallet_name} only owns {available} {currency_emoji}.*"
        ))
        .into(),
        WithdrawError::Currency(e) => e.into(),
        WithdrawError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_withdrawal() {
        let withdrawal = Withdrawal {
            wallet_name: "Team".into(),
            character_name: "Ash".into(),
            currency_emoji: ":coin:".into(),
            amount: 300,
        };

        assert_eq!(
            "***Ash** has withdrawn 300 :coin: from **Team***!",
            render_withdrawal(&withdrawal)
        );
    }

    #[test]
    fn renders_insufficient_funds() {
        let error = into_command_error(WithdrawError::InsufficientFunds {
            wallet_name: "Team".into(),
            currency_emoji: ":coin:".into(),
            requested: 5,
            available: 3,
        });

        assert_eq!(
            "**Unable to pay 5 :coin:.**\n*Team only owns 3 :coin:.*",
            error.to_string()
        );
    }
}
