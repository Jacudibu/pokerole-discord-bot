//! Buttons which do nothing apart from telling the user so.

use pokerole_discord_bot::Error;
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};

pub fn is_ignore(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && interaction.data.custom_id.split('_').next() == Some("ignore")
}

pub async fn handle(ctx: &Context, interaction: &ComponentInteraction) -> Result<(), Error> {
    let message = CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .content("That tickles!");
    interaction
        .create_response(ctx, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}
