//! `/unretire_character`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_retired_character_name;
use crate::character_post::update_character_post_with_poise_context;
use crate::lookups::find_character;
use backend::character::retirement;
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Error, PoiseContext};

/// Unretire a character.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn unretire_character(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_retired_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;

    retirement::unretire_character(&ctx.data().database, character.id)
        .await
        .map_err(|e| {
            CommandInvocationError::new(format!(
                "Something went wrong when trying to un-retire {}:\n```{e:?}```",
                character.name
            ))
            .should_be_logged()
        })?;

    let message = format!("{} has returned from their retirement.", character.name);
    let _ = ctx.reply(&message).await;
    log_action(
        &ActionType::CharacterUnRetirement,
        LogActionArguments::triggered_by_user(&ctx),
        &message,
    )
    .await;
    ctx.data()
        .cache
        .update_character_names(&ctx.data().database)
        .await;
    update_character_post_with_poise_context(&ctx, character.id).await;
    Ok(())
}
