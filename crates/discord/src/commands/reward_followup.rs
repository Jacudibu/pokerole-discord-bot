use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::character_post::update_character_post_with_poise_context;
use crate::level_up::announce_level_up;
use backend::character::experience::{ExperienceReward, RewardError};
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Error, PoiseContext};

/// What happens after experience has been added to or removed from a character:
/// the character post is updated, a level up is announced and the change is logged.
pub async fn follow_up_on_experience_reward(
    ctx: &PoiseContext<'_>,
    reward: &ExperienceReward,
    amount: i64,
) {
    update_character_post_with_poise_context(ctx, reward.character_id).await;
    announce_level_up(
        ctx,
        &reward.character_name,
        reward.old_experience,
        reward.new_experience,
    )
    .await;
    log_action(
        &ActionType::Reward,
        LogActionArguments::triggered_by_user(ctx),
        render_experience_log(amount, &reward.character_name),
    )
    .await;
}

pub fn render_experience_log(amount: i64, character_name: &str) -> String {
    if amount > 0 {
        format!("Added {amount} experience to {character_name}")
    } else {
        format!(
            "Removed {} experience from {character_name}",
            amount.unsigned_abs()
        )
    }
}

pub fn join_names<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    names.into_iter().collect::<Vec<_>>().join(", ")
}

/// Turns the error into what the global error handler shows to the user.
pub fn into_command_error(error: RewardError) -> Error {
    match error {
        RewardError::GuildNotFound { guild_id } => CommandInvocationError::new(format!(
            "Unable to find the settings of the guild with id {guild_id}. Nothing has been changed."
        ))
        .should_be_logged()
        .into(),
        RewardError::CharacterNotFound { character_name } => CommandInvocationError::new(format!(
            "Unable to find a character named {character_name}. Nothing has been changed.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
        ))
        .should_be_logged()
        .into(),
        RewardError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_added_experience() {
        assert_eq!("Added 5 experience to Ash", render_experience_log(5, "Ash"));
    }

    #[test]
    fn renders_removed_experience() {
        assert_eq!(
            "Removed 5 experience from Ash",
            render_experience_log(-5, "Ash")
        );
    }

    #[test]
    fn joins_names() {
        assert_eq!("Ash, Misty", join_names(["Ash", "Misty"]));
    }

    #[test]
    fn renders_character_not_found() {
        let error = into_command_error(RewardError::CharacterNotFound {
            character_name: "Ash".into(),
        });

        assert!(
            error
                .to_string()
                .starts_with("Unable to find a character named Ash.")
        );
    }
}
