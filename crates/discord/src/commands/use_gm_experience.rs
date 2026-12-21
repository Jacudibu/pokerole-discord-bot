use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_owned_character_name;
use crate::character_post::update_character_post_with_poise_context;
use crate::emoji::get_character_emoji;
use crate::level_up::announce_level_up;
use crate::lookups::{ensure_user_exists, find_character};
use crate::{Error, PoiseContext};
use backend::character::gm_experience::{
    self, UseGmExperienceError, UseGmExperienceRequest, UsedGmExperience,
};
use backend::errors::{CommandInvocationError, ValidationError};

/// Apply your stored GM Experience to one of your characters.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn use_gm_experience(
    ctx: PoiseContext<'_>,
    #[min = 1_i64] amount: i64,
    #[autocomplete = "autocomplete_owned_character_name"] character: String,
) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    ensure_user_exists(&ctx, user_id, guild_id as i64).await;
    let character = find_character(ctx.data(), guild_id, &character).await?;

    let request = UseGmExperienceRequest {
        guild_id: guild_id as i64,
        character_id: character.id,
        character_user_id: character.user_id as i64,
        character_name: character.name,
        amount,
    };
    let used = gm_experience::use_gm_experience(&ctx.data().database, user_id, request)
        .await
        .map_err(into_command_error)?;

    let emoji = get_character_emoji(ctx.serenity_context(), ctx.data(), character.id).await;
    let message = render_used_gm_experience(&used, &emoji.unwrap_or_default());

    // The experience has moved, so a failed reply must not skip the log entry or the post update.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action(
        &ActionType::UseGMExperience,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;

    update_character_post_with_poise_context(&ctx, character.id).await;
    // Sent afterwards, so the level up message is always second.
    announce_level_up(
        &ctx,
        &used.character_name,
        used.old_experience,
        used.new_experience,
    )
    .await;
    reply_result?;
    Ok(())
}

fn render_used_gm_experience(used: &UsedGmExperience, emoji: &str) -> String {
    format!(
        "Used {} GM Experience on {}{}!",
        used.amount, emoji, used.character_name
    )
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: UseGmExperienceError) -> Error {
    match error {
        UseGmExperienceError::NotYourCharacter { character_name } => ValidationError::new(format!(
            "You don't seem to own a character named {character_name} on this server."
        ))
        .into(),
        UseGmExperienceError::NotEnoughGmExperience {
            requested,
            available,
        } => ValidationError::new(format!(
            "Cannot use {requested} GM Experience, you only own {available}."
        ))
        .into(),
        UseGmExperienceError::UserNotFound { user_id, guild_id } => {
            CommandInvocationError::new(format!(
                "Was unable to find a user with id {user_id} in guild with id {guild_id} in database!"
            ))
            .should_be_logged()
            .into()
        }
        UseGmExperienceError::CharacterNotFound { character_name } => {
            CommandInvocationError::new(format!(
                "Unable to find a character named {character_name}.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
            ))
            .should_be_logged()
            .into()
        }
        UseGmExperienceError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_used_gm_experience() {
        let used = UsedGmExperience {
            character_name: "Ash".into(),
            amount: 4,
            old_experience: 50,
            new_experience: 54,
        };

        assert_eq!(
            "Used 4 GM Experience on :cat:Ash!",
            render_used_gm_experience(&used, ":cat:")
        );
    }

    #[test]
    fn renders_not_enough_gm_experience() {
        let error = into_command_error(UseGmExperienceError::NotEnoughGmExperience {
            requested: 5,
            available: 3,
        });

        assert_eq!(
            "Cannot use 5 GM Experience, you only own 3.",
            error.to_string()
        );
    }
}
