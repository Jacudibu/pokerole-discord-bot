//! `/upgrade_backpack`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_owned_character_name;
use crate::character_post::update_character_post_with_poise_context;
use crate::confirmation::ask_for_confirmation;
use crate::lookups::{ensure_guild_exists, find_character};
use crate::purchase_flow::{quote_error, render_purchase_error};
use crate::{Error, PoiseContext};
use backend::character::purchases::{
    BackpackQuote, PurchaseError, purchase_backpack_upgrade, quote_backpack_upgrade,
};
use backend::errors::CommandInvocationError;
use backend::money::currency::get_guild_default_currency;

const CONFIRM: &str = "upgrade_backpack_proceed";
const ABORT: &str = "upgrade_backpack_abort";

/// See what it takes to upgrade your backpack!
#[poise::command(slash_command, guild_only)]
pub async fn upgrade_backpack(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_owned_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    let character = find_character(ctx.data(), guild_id as u64, &character).await?;
    ensure_guild_exists(&ctx, guild_id).await?;
    let database = &ctx.data().database;
    let currency = get_guild_default_currency(database, guild_id).await?;
    let user_id = ctx.author().id.get() as i64;
    let quote = quote_backpack_upgrade(database, user_id, character.id, currency.id)
        .await
        .map_err(quote_error)?;

    if !quote.is_affordable() {
        return Err(CommandInvocationError::new(render_unaffordable(
            &character.name,
            &currency.emoji,
            &quote,
        ))
        .into());
    }

    let question = format!(
        "**Upgrading {}'s backpack to {} slots will require {} {}.**",
        character.name, quote.target_slots, quote.price, currency.emoji,
    );
    let Some(pending) = ask_for_confirmation(ctx, question, CONFIRM, ABORT).await? else {
        return Ok(());
    };

    if let Err(error) =
        purchase_backpack_upgrade(database, user_id, character.id, currency.id, &quote).await
    {
        if let PurchaseError::Database(_) = error {
            log::error!(
                "The backpack upgrade for character {} failed: {error}",
                character.id
            );
        }
        return pending.finish(render_purchase_error(&error)).await;
    }

    log_action(
        &ActionType::Payment,
        LogActionArguments::triggered_by_user(&ctx),
        format!(
            "Removed {} {} from {}",
            quote.price, currency.emoji, character.name
        ),
    )
    .await;
    log_action(
        &ActionType::BackpackUpgrade,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Increased {}'s backpack size by 1", character.name),
    )
    .await;

    pending.finish("Upgrade successful!").await?;
    update_character_post_with_poise_context(&ctx, character.id).await;
    Ok(())
}

fn render_unaffordable(name: &str, emoji: &str, quote: &BackpackQuote) -> String {
    format!(
        "**Unable to upgrade {name}'s backpack.**\n*Upgrading to {} slots would require {} {emoji}. Right now, {name} only owns {} {emoji}.*",
        quote.target_slots, quote.price, quote.owned_money
    )
}
