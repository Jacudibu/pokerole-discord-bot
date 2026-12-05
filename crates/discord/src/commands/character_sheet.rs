//! `/character_sheet`

use crate::autocompletion::autocomplete_character_name;
use crate::lookups::find_character;
use backend::character::post::post_channel_id;
use backend::errors::CommandInvocationError;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Pulls up a link to a character sheet
#[poise::command(slash_command, guild_only)]
pub async fn character_sheet(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;

    let channel_id = post_channel_id(&ctx.data().database, character.id)
        .await
        .map_err(|e| {
            CommandInvocationError::new(format!(
                "Encountered an error when looking up character {} (id {}) in db: {e}",
                character.name, character.id
            ))
        })?;

    let _ = ctx
        .send(
            CreateReply::default()
                .content(format!("<#{channel_id}>"))
                .ephemeral(true),
        )
        .await;
    Ok(())
}
