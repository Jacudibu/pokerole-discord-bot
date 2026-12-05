use super::reward_new_player_help::track_and_reward;
use crate::autocompletion::autocomplete_character_name;
use backend::character::new_player_help::NewPlayerHelp;
use pokerole_discord_bot::{Error, PoiseContext};

/// Reward players for giving a tour to new characters.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_giving_tour(
    ctx: PoiseContext<'_>,
    #[description = "Who gave the tutorial?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
) -> Result<(), Error> {
    track_and_reward(&ctx, character, NewPlayerHelp::Tour).await
}
