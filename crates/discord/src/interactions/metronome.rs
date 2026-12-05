//! The "Use Metronome" button below `/move metronome`.

use crate::Error;
use crate::commands::metronome::metronome_text;
use crate::data::Data;
use crate::game_data_lookup::GameDataLookup;
use crate::interactions::disable_button::disable_used_button;
use serenity::all::{ComponentInteraction, ComponentInteractionDataKind, Context};

pub const CUSTOM_ID: &str = "metronome";

pub fn is_metronome(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && interaction.data.custom_id == CUSTOM_ID
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    disable_used_button(ctx, interaction).await?;
    let game_data = data
        .game
        .get_by_interaction(&interaction, &data.database)
        .await;
    interaction
        .message
        .reply(ctx, metronome_text(game_data))
        .await?;
    Ok(())
}
