use backend::character::spar::{self, SparError, SparParticipant, SparringSession};
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{
    ActionType, Error, LogActionArguments, PoiseContext, announce_level_up,
    autocomplete_character_name, log_action, parse_character_names, parse_variadic_args,
    send_error, update_character_post_with_poise_context,
};

/// Reward players for sparring outside of quests.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_spar(
    ctx: PoiseContext<'_>,
    #[description = "Which characters are sparring?"]
    #[autocomplete = "autocomplete_character_name"]
    character1: String,
    #[description = "Which characters are sparring?"]
    #[autocomplete = "autocomplete_character_name"]
    character2: String,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let names = parse_variadic_args(
        character1,
        Some(character2),
        character3,
        character4,
        character5,
        character6,
        character7,
        character8,
        character9,
    );
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = match parse_character_names(&ctx, guild_id, &names).await {
        Ok(characters) => characters,
        Err(error) => return send_error(&ctx, &error).await,
    };
    let participants = characters
        .into_iter()
        .map(|x| SparParticipant {
            character_id: x.id,
            character_name: x.name,
        })
        .collect();

    let session = spar::track_sparring(&ctx.data().database, guild_id as i64, participants)
        .await
        .map_err(into_command_error)?;

    // The session is tracked, so a failed reply must not skip the log entries or post updates.
    let defer_result = ctx.defer().await;
    for participant in &session.participants {
        log_action(
            &ActionType::Spar,
            LogActionArguments::triggered_by_user(&ctx),
            format!(
                "Tracked a sparring session for {}!",
                participant.character_name
            ),
        )
        .await;
        update_character_post_with_poise_context(&ctx, participant.character_id).await;

        if let Some(reward) = &participant.reward {
            announce_level_up(
                &ctx,
                &participant.character_name,
                reward.old_experience,
                reward.new_experience,
            )
            .await;
            log_action(
                &ActionType::Reward,
                LogActionArguments::triggered_by_user(&ctx),
                render_reward_log(session.experience_value, &participant.character_name),
            )
            .await;
        }
    }

    let reply_result = ctx.say(render_sparring_session(&session)).await;
    defer_result?;
    reply_result?;
    Ok(())
}

fn render_sparring_session(session: &SparringSession) -> String {
    let names = |rewarded_only: bool| {
        session
            .participants
            .iter()
            .filter(|x| !rewarded_only || x.reward.is_some())
            .map(|x| x.character_name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let rewarded_count = session
        .participants
        .iter()
        .filter(|x| x.reward.is_some())
        .count();

    if rewarded_count == 0 {
        format!(
            "Tracked a sparring session for {}.\n*Everyone's already reached the weekly limit for sparring exp rewards.*",
            names(false)
        )
    } else if rewarded_count != session.participants.len() {
        format!(
            "Tracked a sparring session for {}.\n{} received {} experience points. *(Everyone who did not receive any already reached the weekly limit)*",
            names(false),
            names(true),
            session.experience_value
        )
    } else {
        format!(
            "Tracked a sparring session for {}.\n{} received {} experience points!",
            names(false),
            names(true),
            session.experience_value
        )
    }
}

fn render_reward_log(amount: i64, character_name: &str) -> String {
    if amount > 0 {
        format!("Added {amount} experience to {character_name}")
    } else {
        format!(
            "Removed {} experience from {character_name}",
            amount.unsigned_abs()
        )
    }
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: SparError) -> Error {
    match error {
        SparError::GuildNotFound { guild_id } => CommandInvocationError::new(format!(
            "Unable to find the settings of the guild with id {guild_id}. Nothing has been tracked."
        ))
        .should_be_logged()
        .into(),
        SparError::CharacterNotFound { character_name } => CommandInvocationError::new(format!(
            "Unable to find a character named {character_name}. Nothing has been tracked.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
        ))
        .should_be_logged()
        .into(),
        SparError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend::character::spar::{ExperienceChange, TrackedParticipant};

    fn session(rewarded: [bool; 2]) -> SparringSession {
        let participants = ["Ash", "Gary"]
            .into_iter()
            .zip(rewarded)
            .map(|(name, rewarded)| TrackedParticipant {
                character_id: 1,
                character_name: name.into(),
                reward: rewarded.then_some(ExperienceChange {
                    old_experience: 0,
                    new_experience: 5,
                }),
            })
            .collect();
        SparringSession {
            experience_value: 5,
            participants,
        }
    }

    #[test]
    fn renders_everyone_rewarded() {
        assert_eq!(
            "Tracked a sparring session for Ash, Gary.\nAsh, Gary received 5 experience points!",
            render_sparring_session(&session([true, true]))
        );
    }

    #[test]
    fn renders_some_rewarded() {
        assert_eq!(
            "Tracked a sparring session for Ash, Gary.\nAsh received 5 experience points. *(Everyone who did not receive any already reached the weekly limit)*",
            render_sparring_session(&session([true, false]))
        );
    }

    #[test]
    fn renders_nobody_rewarded() {
        assert_eq!(
            "Tracked a sparring session for Ash, Gary.\n*Everyone's already reached the weekly limit for sparring exp rewards.*",
            render_sparring_session(&session([false, false]))
        );
    }
}
