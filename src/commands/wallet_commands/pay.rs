use crate::commands::autocompletion::{
    autocomplete_currency_name, autocomplete_owned_character_name, autocomplete_wallet_name,
};
use crate::commands::wallet_commands::update_wallet_post;
use crate::commands::{
    Error, ensure_character_has_currency, ensure_user_owns_character, find_character, find_wallet,
};
use crate::shared::action_log::{ActionType, LogActionArguments, log_action_or_warn};
use crate::shared::cache::{CharacterCacheItem, WalletCacheItem};
use crate::shared::character::update_character_post_with_poise_context;
use crate::shared::{PoiseContext, persistence};

async fn transfer_money_from_character_to_wallet<'a>(
    ctx: &PoiseContext<'a>,
    guild_id: i64,
    character: CharacterCacheItem,
    wallet: WalletCacheItem,
    currency_name: String,
    amount: i64,
) -> Result<(), Error> {
    ctx.defer().await?;
    ensure_user_owns_character(ctx.author(), &character)?;

    let currency =
        persistence::get_currency(&ctx.data().database, guild_id, &currency_name).await?;
    let mut transaction = ctx.data().database.begin().await?;
    let current_character_amount =
        ensure_character_has_currency(&mut transaction, &character, &currency, amount, "pay")
            .await?;
    let current_wallet_amount =
        persistence::get_currency_wallet_amount(&mut transaction, currency.id, wallet.id).await?;

    persistence::set_currency_character_amount(
        &mut transaction,
        currency.id,
        character.id,
        current_character_amount,
        current_character_amount - amount,
    )
    .await?;

    persistence::set_currency_wallet_amount(
        &mut transaction,
        currency.id,
        wallet.id,
        current_wallet_amount,
        current_wallet_amount + amount,
    )
    .await?;

    let message = format!(
        "***{}** paid {} {} to **{}***!",
        character.name, amount, currency.emoji, wallet.name
    );

    transaction.commit().await?;

    // The money has moved, so a failed reply must not skip the log entry or the post updates.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action_or_warn(
        &ActionType::WalletPayment,
        LogActionArguments::triggered_by_user(ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(ctx, character.id).await;
    update_wallet_post(ctx, wallet.id).await;
    reply_result?;
    Ok(())
}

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

    transfer_money_from_character_to_wallet(
        &ctx,
        guild_id as i64,
        character,
        wallet,
        currency,
        amount as i64,
    )
    .await
}
