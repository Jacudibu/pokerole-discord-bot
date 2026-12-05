use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::lookups::ensure_user_exists;
use backend::character::gm_experience::{self, StoreGmExperienceError, StoredGmExperience};
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Error, PoiseContext};

/// Store your GM Experience after a quest.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn store_gm_experience(
    ctx: PoiseContext<'_>,
    #[min = 1_i64]
    #[max = 100_i64]
    amount: i64,
) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_user_exists(&ctx, user_id, guild_id).await;

    let stored =
        gm_experience::store_gm_experience(&ctx.data().database, guild_id, user_id, amount)
            .await
            .map_err(into_command_error)?;
    let message = render_stored_gm_experience(&stored, &ctx.author().to_string());

    // The experience is stored, so a failed reply must not skip the log entry.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action(
        &ActionType::StoreGMExperience,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;
    reply_result?;
    Ok(())
}

fn render_stored_gm_experience(stored: &StoredGmExperience, user: &str) -> String {
    format!("{} stored {} GM Experience!", user, stored.amount)
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: StoreGmExperienceError) -> Error {
    match error {
        StoreGmExperienceError::UserNotFound { user_id, guild_id } => {
            CommandInvocationError::new(format!(
                "Was unable to find a user with id {user_id} in guild with id {guild_id} in database!"
            ))
            .should_be_logged()
            .into()
        }
        StoreGmExperienceError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_stored_gm_experience() {
        assert_eq!(
            "<@500> stored 4 GM Experience!",
            render_stored_gm_experience(&StoredGmExperience { amount: 4 }, "<@500>")
        );
    }
}
