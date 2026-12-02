use crate::Error;
use crate::shared::cache::CharacterCacheItem;
use crate::shared::data::Data;
use crate::shared::enums::MysteryDungeonRank;
use crate::shared::utility::{input_validation, level_calculations};
use crate::shared::{PoiseContext, emoji};
use poise::Command;

mod character_sheet;
mod create_character;
mod create_character_post;
mod edit_character;
mod purchase_responses;
mod reset_character_stats;
mod retire_character;
mod unlock_hidden_ability;
mod unretire_character;
mod upgrade_backpack;

pub fn get_all_commands() -> Vec<Command<Data, Error>> {
    vec![
        character_sheet::character_sheet(),
        edit_character::edit_character(),
        create_character::create_character(),
        create_character::initialize_character(),
        create_character_post::create_character_post(),
        upgrade_backpack::upgrade_backpack(),
        unlock_hidden_ability::unlock_hidden_ability(),
        reset_character_stats::reset_character_stats(),
        retire_character::retire_character(),
        unretire_character::unretire_character(),
    ]
}

// /// Trigger an update for all character sheets.
// #[poise::command(
//     slash_command,
//     guild_only,
//     default_member_permissions = "ADMINISTRATOR"
// )]
// async fn update_all_character_posts(ctx: Context<'_>) -> Result<(), Error> {
//     if ctx.author().id.get() != ADMIN_ID {
//         return send_error(
//             &ctx,
//             &format!(
//                 "Sorry, but this command is so unbelievably spam-inducing that it's only available for {}.",
//                 ADMIN_PING_STRING
//             ),
//         )
//         .await;
//     }
//
//     let _ = ctx.defer_ephemeral().await;
//     for record in sqlx::query!("SELECT id from character")
//         .fetch_all(&ctx.data().database)
//         .await
//         .unwrap()
//     {
//         update_character_post(&ctx, record.id).await;
//     }
//
//     let _ = send_ephemeral_reply(&ctx, "Done!").await;
//     Ok(())
// }

/// Sends a message if the gained experience was enough to reach a new level.
pub async fn announce_level_up<'a>(
    ctx: &PoiseContext<'a>,
    name: &str,
    old_experience: i64,
    new_experience: i64,
) {
    let old_level = level_calculations::calculate_level_from_experience(old_experience);
    let new_level = level_calculations::calculate_level_from_experience(new_experience);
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

pub fn validate_user_input<'a>(text: &str) -> Result<(), &'a str> {
    input_validation::validate_user_input(text, 30)
}

pub fn build_character_list(characters: &[CharacterCacheItem]) -> String {
    characters
        .iter()
        .map(|x| x.name.as_str())
        .collect::<Vec<&str>>()
        .join(", ")
}
