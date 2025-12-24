use crate::shared::{PoiseContext, constants};
use crate::{Error, shared};
use serenity::all::CreateMessage;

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
    if (ctx.author().id.get() != 197790856692891649) {
        ctx.say("You are not supposed to use this command.").await?;

        // TODO: send_error_to_log_channel code duplication // FIXME by extracting it into shared with serenitycontext as arg
        let _ = constants::ERROR_LOG_CHANNEL
            .send_message(
                ctx,
                CreateMessage::new().content(format!(
                    "{} managed to call the admin_intervention command. Blocked it.",
                    ctx.author().name
                )),
            )
            .await;

        return Ok(());
    }

    ctx.defer().await?;

    match task {
        InterventionTask::TriggerWeeklyReset => {
            shared::shared_actions::execute_weekly_reset(
                ctx.serenity_context(),
                &ctx.data().database,
            )
            .await
        }?,
    }

    ctx.say("Done").await?;
    Ok(())
}
