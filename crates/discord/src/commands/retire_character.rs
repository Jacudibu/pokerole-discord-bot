//! `/retire_character`

use crate::action_log::LogActionArguments;
use crate::autocompletion::autocomplete_character_name;
use crate::lookups::find_character;
use crate::retirement::retire;
use backend::character::CharacterRef;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::UserId;

/// Removes a character from this guilds roster.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn retire_character(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;

    let _ = ctx.defer().await;

    let message = retire(
        ctx.serenity_context(),
        ctx.data(),
        LogActionArguments::triggered_by_user(&ctx),
        &CharacterRef {
            id: character.id,
            name: character.name,
        },
        UserId::new(character.user_id),
    )
    .await?;

    let _ = ctx.reply(message).await;
    Ok(())
}
