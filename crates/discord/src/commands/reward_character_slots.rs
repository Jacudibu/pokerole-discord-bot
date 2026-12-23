use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::lookups::{ensure_guild_exists, ensure_user_exists};
use crate::{Error, PoiseContext};
use backend::character::slots::{self, RewardSlotsError, RewardedSlots};
use backend::errors::{CommandInvocationError, ValidationError};
use serenity::all::Member;

/// Reward a player with additional character slots.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_character_slots(
    ctx: PoiseContext<'_>,
    #[description = "Which player?"] player: Member,
    #[description = "How many slots? Use a negative number to take rewarded slots away again."]
    #[min = -100_i64]
    #[max = 100_i64]
    amount: i64,
) -> Result<(), Error> {
    if amount == 0 {
        return Err(ValidationError::new("The amount can't be 0.").into());
    }

    let user_id = player.user.id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;
    ensure_user_exists(&ctx, user_id, guild_id).await;

    let rewarded = slots::reward_character_slots(&ctx.data().database, guild_id, user_id, amount)
        .await
        .map_err(into_command_error)?;
    let message = render_rewarded_slots(&rewarded, &player.to_string());

    // The slots are stored, so a failed reply must not skip the log entry.
    let reply_result = ctx.say(&message).await.map(|_| ());
    log_action(
        &ActionType::Reward,
        LogActionArguments::triggered_by_user(&ctx),
        message,
    )
    .await;
    reply_result?;
    Ok(())
}

fn render_rewarded_slots(rewarded: &RewardedSlots, user: &str) -> String {
    let verb = if rewarded.amount < 0 {
        "lost"
    } else {
        "received"
    };
    let amount = rewarded.amount.abs();
    let plural = if amount == 1 { "" } else { "s" };
    format!(
        "{user} {verb} {amount} character slot{plural}! (Total bonus slots: {})",
        rewarded.total_bonus
    )
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: RewardSlotsError) -> Error {
    match error {
        RewardSlotsError::NotEnoughBonusSlots { available } => ValidationError::new(format!(
            "Only slots which were rewarded before can be taken away, and this player has {available} of those."
        ))
        .into(),
        RewardSlotsError::UserNotFound { user_id, guild_id } => {
            CommandInvocationError::new(format!(
                "Was unable to find a user with id {user_id} in guild with id {guild_id} in database!"
            ))
            .should_be_logged()
            .into()
        }
        RewardSlotsError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(amount: i64, total_bonus: i64) -> String {
        render_rewarded_slots(
            &RewardedSlots {
                amount,
                total_bonus,
            },
            "<@500>",
        )
    }

    #[test]
    fn renders_rewarded_slots() {
        assert_eq!(
            "<@500> received 1 character slot! (Total bonus slots: 3)",
            render(1, 3)
        );
        assert_eq!(
            "<@500> lost 2 character slots! (Total bonus slots: 0)",
            render(-2, 0)
        );
    }
}
