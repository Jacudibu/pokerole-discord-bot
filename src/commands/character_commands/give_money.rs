use crate::commands::autocompletion::autocomplete_character_name;
use crate::commands::autocompletion::autocomplete_currency_name;
use crate::commands::autocompletion::autocomplete_owned_character_name;
use crate::commands::{
    Error, ensure_character_has_currency, ensure_user_owns_character, find_character,
};
use crate::shared::action_log::{ActionType, LogActionArguments, log_action_or_warn};
use crate::shared::cache::CharacterCacheItem;
use crate::shared::character::update_character_post_with_poise_context;
use crate::shared::errors::ValidationError;
use crate::shared::{PoiseContext, persistence};

async fn transfer_money_between_characters<'a>(
    ctx: &PoiseContext<'a>,
    guild_id: i64,
    giver: CharacterCacheItem,
    receiver: CharacterCacheItem,
    currency_name: String,
    amount: i64,
) -> Result<(), Error> {
    ctx.defer().await?;
    ensure_user_owns_character(ctx.author(), &giver)?;

    let currency =
        persistence::get_currency(&ctx.data().database, guild_id, &currency_name).await?;

    if giver.id == receiver.id {
        return Err(Box::new(ValidationError::new(format!(
            "*You successfully transferred {} {} from your left to your right hand. Ha. Ha.*",
            amount, currency.emoji,
        ))));
    }

    let mut transaction = ctx.data().database.begin().await?;
    let giver_current_amount =
        ensure_character_has_currency(&mut transaction, &giver, &currency, amount, "give").await?;
    let receiver_current_amount =
        persistence::get_currency_character_amount(&mut transaction, currency.id, receiver.id)
            .await?;

    persistence::set_currency_character_amount(
        &mut transaction,
        currency.id,
        giver.id,
        giver_current_amount,
        giver_current_amount - amount,
    )
    .await?;

    persistence::set_currency_character_amount(
        &mut transaction,
        currency.id,
        receiver.id,
        receiver_current_amount,
        receiver_current_amount + amount,
    )
    .await?;

    let message = format!(
        "***{}** gave {} {} to **{}***!",
        giver.name, amount, currency.emoji, receiver.name
    );

    transaction.commit().await?;

    // The money has moved, so a failed reply must not skip the log entry or the post updates.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action_or_warn(
        &ActionType::TradeOutgoing,
        LogActionArguments::triggered_by_user(ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(ctx, receiver.id).await;
    update_character_post_with_poise_context(ctx, giver.id).await;
    reply_result?;
    Ok(())
}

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

    transfer_money_between_characters(
        &ctx,
        guild_id as i64,
        giver,
        receiver,
        currency,
        amount as i64,
    )
    .await
}
