//! `/reset_character_stats`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_character_name;
use crate::character_post::update_character_post_with_poise_context;
use crate::game_data_lookup::GameDataLookup;
use crate::lookups::find_character;
use backend::character::stat_reset::reset_stats;
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Error, PoiseContext};

/// Resets a characters stats to its default values.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reset_character_stats(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    reset_stats(&ctx.data().database, game_data, character.id)
        .await
        .map_err(|e| {
            CommandInvocationError::new(format!(
                "Something went wrong when resetting {}'s stats: {e}",
                character.name
            ))
            .should_be_logged()
        })?;
    update_character_post_with_poise_context(&ctx, character.id).await;

    let _ = ctx
        .reply(format!("{}'s stats have been reset.", character.name))
        .await;
    log_action(
        &ActionType::CharacterStatReset,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Reset {}'s stats", character.name),
    )
    .await;
    Ok(())
}
