//! `/sacrifice_character`, only registered on the CoC server

use super::character_deletion::{
    log_if_unexpected, quote_error, render_abandoned_wallets, render_abandoned_wallets_warning,
    render_deletion_error, update_posts_after_deletion,
};
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_character_name;
use crate::confirmation::ask_for_confirmation;
use crate::lookups::{ensure_user_exists, find_character};
use crate::{Error, PoiseContext};
use backend::character::deletion;

const CONFIRM: &str = "sacrifice_character_proceed";
const ABORT: &str = "sacrifice_character_abort";

/// Deletes a character for good. Their player gets half of the experience as GM Experience.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn sacrifice_character(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;
    ensure_user_exists(&ctx, character.user_id as i64, guild_id as i64).await;
    let database = &ctx.data().database;
    let quote = deletion::quote_sacrifice(database, guild_id as i64, character.id)
        .await
        .map_err(quote_error)?;

    // Includes the player, as they get the reward.
    let name = character.get_autocomplete_name();
    let question = format!(
        "**Do you really want to sacrifice {name}? Their player will get {} GM Experience.**\nThis can't be undone. Their stats, money and quest history will be gone.{}",
        quote.gm_experience,
        render_abandoned_wallets_warning(&quote.abandoned_wallets)
    );
    let Some(pending) = ask_for_confirmation(ctx, question, CONFIRM, ABORT).await? else {
        return Ok(());
    };

    let result =
        deletion::sacrifice_character(database, guild_id as i64, character.id, &quote).await;
    let deleted = match result {
        Ok(deleted) => deleted,
        Err(error) => {
            log_if_unexpected(&error, character.id);
            return pending.finish(render_deletion_error(&error)).await;
        }
    };

    // The character is gone, so a failed reply must not skip the log entry or the post updates.
    let message = format!(
        "{name} has been sacrificed. Their player got {} GM Experience.{}",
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
