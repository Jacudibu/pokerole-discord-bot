//! `/create_character_post`

use crate::autocompletion::autocomplete_character_name;
use crate::character_post::update_character_post_with_poise_context;
use crate::lookups::find_character;
use backend::character::post::{SetPostError, set_post_location};
use backend::errors::CommandInvocationError;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::CreateMessage;

/// Posts a new character stat post which will be auto-updated whenever changes occur.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_character_post(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    name: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &name).await?;

    let message = ctx
        .channel_id()
        .send_message(
            ctx,
            CreateMessage::new().content(
                "[Placeholder. This should get replaced or deleted within a couple seconds.]",
            ),
        )
        .await?;

    if let Err(e) = set_post_location(
        &ctx.data().database,
        character.id,
        message.channel_id.get() as i64,
        message.id.get() as i64,
    )
    .await
    {
        message.delete(ctx).await?;
        return Err(render_error(&e).into());
    }

    ctx.send(
        CreateReply::default()
            .content("Post has been created!")
            .ephemeral(true),
    )
    .await?;
    update_character_post_with_poise_context(&ctx, character.id).await;
    ctx.data()
        .cache
        .update_character_names(&ctx.data().database)
        .await;
    Ok(())
}

fn render_error(error: &SetPostError) -> CommandInvocationError {
    match error {
        SetPostError::UnknownCharacter => CommandInvocationError::new(
            "Something went wrong! Does a character with this name exist on this server for this specific player?",
        ),
        SetPostError::Database(e) => CommandInvocationError::new(format!(
            "Something went wrong when saving the character post: {e}"
        ))
        .should_be_logged(),
    }
}
