use crate::error_log::send_error_to_log_channel;
use crate::events::weekly_reset;
use pokerole_discord_bot::{Error, PoiseContext};

#[derive(PartialEq, Eq, Copy, Clone, Debug, poise::ChoiceParameter)]
enum InterventionTask {
    TriggerWeeklyReset,
}

/// Does admin things. Ignore this.
#[poise::command(slash_command, dm_only, owners_only)]
pub async fn admin_intervention(
    ctx: PoiseContext<'_>,
    task: InterventionTask,
) -> Result<(), Error> {
    if ctx.author().id.get() != 197790856692891649 {
        ctx.say("You are not supposed to use this command.").await?;

        send_error_to_log_channel(
            ctx.serenity_context(),
            format!(
                "{} managed to call the admin_intervention command. Blocked it.",
                ctx.author().name
            ),
        )
        .await;

        return Ok(());
    }

    ctx.defer().await?;

    match task {
        InterventionTask::TriggerWeeklyReset => {
            weekly_reset::execute(ctx.serenity_context(), &ctx.data().database).await?
        }
    }

    ctx.say("Done").await?;
    Ok(())
}
