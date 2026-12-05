//! `/metronome`

use crate::game_data_lookup::GameDataLookup;
use game_data::GameData;
use pokerole_discord_bot::{Error, PoiseContext};
use rand::prelude::IteratorRandom;

/// Use the most randomest of moves!
#[poise::command(slash_command)]
pub async fn metronome(ctx: PoiseContext<'_>) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    ctx.say(metronome_text(game_data)).await?;
    Ok(())
}

/// The description of a randomly selected move.
pub fn metronome_text(data: &GameData) -> String {
    let move_name = data
        .move_names
        .iter()
        .choose(&mut rand::rng())
        .expect("There should be a name.");
    match data.moves.get(&move_name.to_lowercase()) {
        Some(poke_move) => poke_move.build_string(),
        None => format!(
            "Error: randomness rolled {move_name}, but there was no move with that name defined? This should never happen. D:"
        ),
    }
}
