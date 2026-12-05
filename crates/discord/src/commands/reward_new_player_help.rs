use super::reward_followup::{follow_up_on_experience_reward, into_command_error};
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::lookups::{parse_character_names, send_error};
use backend::character::CharacterRef;
use backend::character::new_player_help::{self, NewPlayerHelp};
use pokerole_discord_bot::{Error, PoiseContext};

/// Tracks a combat tutorial or tour of a character, and rewards them for it.
pub async fn track_and_reward(
    ctx: &PoiseContext<'_>,
    character_name: String,
    help: NewPlayerHelp,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = match parse_character_names(ctx, guild_id, &[character_name]).await {
        Ok(characters) => characters,
        Err(error) => return send_error(ctx, &error).await,
    };
    let Some(character) = characters.into_iter().next() else {
        return send_error(ctx, "Unable to find a character with that name.").await;
    };

    let target = CharacterRef {
        id: character.id,
        name: character.name,
    };
    let tracked =
        new_player_help::track_new_player_help(&ctx.data().database, guild_id as i64, target, help)
            .await
            .map_err(into_command_error)?;
    let reward = &tracked.reward;
    let amount = reward.new_experience - reward.old_experience;

    // It is tracked and rewarded, so a failed reply must not skip the follow up.
    let defer_result = ctx.defer().await;
    log_action(
        &action_type(help),
        LogActionArguments::triggered_by_user(ctx),
        render_help_log(help, &reward.character_name),
    )
    .await;
    follow_up_on_experience_reward(ctx, reward, amount).await;

    let reply_result = ctx
        .say(render_reply(help, &reward.character_name, amount))
        .await;
    defer_result?;
    reply_result?;
    Ok(())
}

fn action_type(help: NewPlayerHelp) -> ActionType {
    match help {
        NewPlayerHelp::CombatTutorial => ActionType::NewPlayerCombatTutorial,
        NewPlayerHelp::Tour => ActionType::NewPlayerTour,
    }
}

fn render_help_log(help: NewPlayerHelp, character_name: &str) -> String {
    match help {
        NewPlayerHelp::CombatTutorial => format!("{character_name} gave a combat tutorial!"),
        NewPlayerHelp::Tour => format!("{character_name} gave a tour to a new character!"),
    }
}

fn render_reply(help: NewPlayerHelp, character_name: &str, amount: i64) -> String {
    let what = match help {
        NewPlayerHelp::CombatTutorial => "a combat tutorial",
        NewPlayerHelp::Tour => "a tour",
    };
    format!(
        "Tracked that {character_name} gave {what}. They gained {amount} experience points as a reward!"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_combat_tutorial() {
        assert_eq!(
            "Tracked that Ash gave a combat tutorial. They gained 5 experience points as a reward!",
            render_reply(NewPlayerHelp::CombatTutorial, "Ash", 5)
        );
        assert_eq!(
            "Ash gave a combat tutorial!",
            render_help_log(NewPlayerHelp::CombatTutorial, "Ash")
        );
    }

    #[test]
    fn renders_tour() {
        assert_eq!(
            "Tracked that Ash gave a tour. They gained 5 experience points as a reward!",
            render_reply(NewPlayerHelp::Tour, "Ash", 5)
        );
        assert_eq!(
            "Ash gave a tour to a new character!",
            render_help_log(NewPlayerHelp::Tour, "Ash")
        );
    }
}
