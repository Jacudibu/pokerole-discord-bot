//! Celebrating level ups.

use crate::emoji;
use backend::character::level::calculate_level_from_experience;
use game_data::enums::MysteryDungeonRank;
use pokerole_discord_bot::PoiseContext;

/// Sends a message if the gained experience was enough to reach a new level.
pub async fn announce_level_up<'a>(
    ctx: &PoiseContext<'a>,
    name: &str,
    old_experience: i64,
    new_experience: i64,
) {
    let old_level = calculate_level_from_experience(old_experience);
    let new_level = calculate_level_from_experience(new_experience);
    if new_level <= old_level {
        return;
    }

    let old_rank = MysteryDungeonRank::from_level(old_level as u8);
    let new_rank = MysteryDungeonRank::from_level(new_level as u8);
    let rank_notification = if new_rank > old_rank {
        format!(" They are now {}!", new_rank)
    } else {
        String::new()
    };

    let _ = ctx
        .say(format!(
            "### {} Level Up! {}\n**{}** just reached level {}!{}",
            emoji::PARTY_POPPER,
            emoji::PARTYING_FACE,
            name,
            new_level,
            rank_notification
        ))
        .await;
}
