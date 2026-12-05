use super::reward_followup::{follow_up_on_experience_reward, into_command_error, join_names};
use crate::autocompletion::autocomplete_character_name;
use crate::lookups::{parse_character_names, parse_variadic_args, send_error};
use backend::character::CharacterRef;
use backend::character::experience;
use pokerole_discord_bot::{Error, PoiseContext};

/// Reward players with experience points.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_experience(
    ctx: PoiseContext<'_>,
    amount: i16,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character1: String,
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
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = match parse_character_names(&ctx, guild_id, &names).await {
        Ok(characters) => characters,
        Err(error) => return send_error(&ctx, &error).await,
    };
    let targets = characters
        .iter()
        .map(|x| CharacterRef {
            id: x.id,
            name: x.name.clone(),
        })
        .collect();

    let amount = amount as i64;
    let rewards = experience::reward_experience(&ctx.data().database, targets, amount)
        .await
        .map_err(into_command_error)?;

    // The experience has been added, so a failed reply must not skip the follow up.
    let defer_result = ctx.defer().await;
    for reward in &rewards {
        follow_up_on_experience_reward(&ctx, reward, amount).await;
    }

    let reply_result = ctx
        .say(render_reward(
            rewards.iter().map(|x| x.character_name.as_str()),
            amount,
        ))
        .await;
    defer_result?;
    reply_result?;
    Ok(())
}

fn render_reward<'a>(names: impl IntoIterator<Item = &'a str>, amount: i64) -> String {
    format!("{} received {amount} experience points!", join_names(names))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_reward() {
        assert_eq!(
            "Ash, Misty received 5 experience points!",
            render_reward(["Ash", "Misty"], 5)
        );
    }
}
