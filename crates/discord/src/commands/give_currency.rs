use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{
    autocomplete_character_name, autocomplete_currency_name, autocomplete_owned_character_name,
};
use crate::character_post::update_character_post_with_poise_context;
use crate::lookups::find_character;
use backend::errors::ValidationError;
use backend::money::give::{self, Gift, GiveError, GiveRequest};
use pokerole_discord_bot::{Error, PoiseContext};

/// Transfer any currency between characters.
#[poise::command(slash_command, guild_only)]
pub async fn give_currency(
    ctx: PoiseContext<'_>,
    #[description = "Who gives the money?"]
    #[autocomplete = "autocomplete_owned_character_name"]
    giver: String,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    #[min = 1_u32] amount: u32,
    #[description = "To whom?"]
    #[autocomplete = "autocomplete_character_name"]
    receiver: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let giver = find_character(ctx.data(), guild_id, &giver).await?;
    let receiver = find_character(ctx.data(), guild_id, &receiver).await?;
    ctx.defer().await?;

    let user_id = ctx.author().id.get() as i64;
    let request = GiveRequest {
        guild_id: guild_id as i64,
        giver_id: giver.id,
        giver_user_id: giver.user_id as i64,
        giver_name: giver.name,
        receiver_id: receiver.id,
        receiver_name: receiver.name,
        currency_name: currency,
        amount: amount as i64,
    };

    let gift = give::give(&ctx.data().database, user_id, request)
        .await
        .map_err(into_command_error)?;
    let message = render_gift(&gift);

    // The money has moved, so a failed reply must not skip the log entry or the post updates.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action(
        &ActionType::TradeOutgoing,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(&ctx, receiver.id).await;
    update_character_post_with_poise_context(&ctx, giver.id).await;
    reply_result?;
    Ok(())
}

fn render_gift(gift: &Gift) -> String {
    format!(
        "***{}** gave {} {} to **{}***!",
        gift.giver_name, gift.amount, gift.currency_emoji, gift.receiver_name
    )
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: GiveError) -> Error {
    match error {
        GiveError::NotYourCharacter { character_name } => ValidationError::new(format!(
            "You don't seem to own a character named {character_name} on this server."
        ))
        .into(),
        GiveError::SameCharacter {
            currency_emoji,
            amount,
        } => ValidationError::new(format!(
            "*You successfully transferred {amount} {currency_emoji} from your left to your right hand. Ha. Ha.*"
        ))
        .into(),
        GiveError::InsufficientFunds {
            character_name,
            currency_emoji,
            requested,
            available,
        } => ValidationError::new(format!(
            "**Unable to give {requested} {currency_emoji}.**\n*{character_name} only owns {available} {currency_emoji}.*"
        ))
        .into(),
        GiveError::Currency(e) => e.into(),
        GiveError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_gift() {
        let gift = Gift {
            giver_name: "Ash".into(),
            receiver_name: "Misty".into(),
            currency_emoji: ":coin:".into(),
            amount: 300,
        };

        assert_eq!(
            "***Ash** gave 300 :coin: to **Misty***!",
            render_gift(&gift)
        );
    }

    #[test]
    fn renders_not_your_character() {
        let error = into_command_error(GiveError::NotYourCharacter {
            character_name: "Ash".into(),
        });

        assert_eq!(
            "You don't seem to own a character named Ash on this server.",
            error.to_string()
        );
    }

    #[test]
    fn renders_same_character() {
        let error = into_command_error(GiveError::SameCharacter {
            currency_emoji: ":coin:".into(),
            amount: 5,
        });

        assert_eq!(
            "*You successfully transferred 5 :coin: from your left to your right hand. Ha. Ha.*",
            error.to_string()
        );
    }

    #[test]
    fn renders_insufficient_funds() {
        let error = into_command_error(GiveError::InsufficientFunds {
            character_name: "Ash".into(),
            currency_emoji: ":coin:".into(),
            requested: 5,
            available: 3,
        });

        assert_eq!(
            "**Unable to give 5 :coin:.**\n*Ash only owns 3 :coin:.*",
            error.to_string()
        );
    }
}
