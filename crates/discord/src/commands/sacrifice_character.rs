//! `/sacrifice_character`, only registered on the CoC server

use super::character_deletion::{
    log_if_unexpected, quote_error, render_abandoned_wallets, render_abandoned_wallets_warning,
    render_deletion_error, update_posts_after_deletion,
};
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_owned_character_name;
use crate::confirmation::ask_for_confirmation;
use crate::lookups::{ensure_user_exists, find_character};
use crate::{Error, PoiseContext};
use backend::character::deletion;

const CONFIRM: &str = "sacrifice_character_proceed";
const ABORT: &str = "sacrifice_character_abort";

/// Delete one of your characters for good, and get half of their experience as GM Experience.
#[poise::command(slash_command, guild_only)]
pub async fn sacrifice_character(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_owned_character_name"]
    character: String,
) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    ensure_user_exists(&ctx, user_id, guild_id as i64).await;
    let character = find_character(ctx.data(), guild_id, &character).await?;
    let database = &ctx.data().database;
    let quote = deletion::quote_sacrifice(database, guild_id as i64, user_id, character.id)
        .await
        .map_err(quote_error)?;

    let question = format!(
        "**Do you really want to sacrifice {} for {} GM Experience?**\nThis can't be undone. Their stats, money and quest history will be gone.{}",
        character.name,
        quote.gm_experience,
        render_abandoned_wallets_warning(&quote.abandoned_wallets)
    );
    let Some(pending) = ask_for_confirmation(ctx, question, CONFIRM, ABORT).await? else {
        return Ok(());
    };

    let result =
        deletion::sacrifice_character(database, guild_id as i64, user_id, character.id, &quote)
            .await;
    let deleted = match result {
        Ok(deleted) => deleted,
        Err(error) => {
            log_if_unexpected(&error, character.id);
            return pending.finish(render_deletion_error(&error)).await;
        }
    };

    // The character is gone, so a failed reply must not skip the log entry or the post updates.
    let message = format!(
        "{} has been sacrificed for {} GM Experience.{}",
        deleted.name,
        quote.gm_experience,
        render_abandoned_wallets(&deleted.abandoned_wallets)
    );
    let reply_result = pending.finish(&message).await;
    log_action(
        &ActionType::CharacterSacrifice,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;
    update_posts_after_deletion(&ctx, &deleted).await;
    reply_result
}
