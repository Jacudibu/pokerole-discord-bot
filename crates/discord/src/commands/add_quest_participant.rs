use super::quest_errors::into_command_error;
use crate::autocompletion::autocomplete_character_name;
use crate::lookups::{parse_character_names, parse_variadic_args};
use crate::quest_post::update_quest_message;
use backend::quest::participants;
use chrono::Utc;
use pokerole_discord_bot::{Error, PoiseContext};

/// Manually add a character to the quest, skipping any waiting queue.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn add_quest_participant(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_character_name"] character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let names = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );
    let quest_id = ctx.channel_id().get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = parse_character_names(&ctx, guild_id, &names).await?;
    let character_ids: Vec<i64> = characters.iter().map(|x| x.id).collect();

    participants::add_participants(
        &ctx.data().database,
        quest_id,
        &character_ids,
        Utc::now().timestamp(),
    )
    .await
    .map_err(into_command_error)?;

    let mut result =
        String::from("Manually signed up the following character(s) for this quest:\n");
    for x in characters {
        result.push_str(&format!("- {} (<@{}>)\n", x.name, x.user_id));
    }

    ctx.say(result).await?;
    update_quest_message(ctx.serenity_context(), ctx.data(), quest_id).await
}
