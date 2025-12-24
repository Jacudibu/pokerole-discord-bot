use crate::shared::SerenityContext;
use serenity::all::{ChannelId, CreateMessage};
use sqlx::{Pool, Sqlite};

pub async fn execute_weekly_reset(
    ctx: &SerenityContext,
    database: &Pool<Sqlite>,
) -> Result<(), String> {
    match sqlx::query!("UPDATE character SET weekly_spar_count = 0")
        .execute(database)
        .await
    {
        Ok(_) => {
            notify_guilds(ctx, database).await?;
            // Updating character posts is disabled until we figure out how to reopen forum threads without sending a message...
            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }
}
async fn notify_guilds(ctx: &SerenityContext, database: &Pool<Sqlite>) -> Result<(), String> {
    match sqlx::query!("SELECT action_log_channel_id FROM guild")
        .fetch_all(database)
        .await
    {
        Ok(records) => {
            let channel_ids: Vec<i64> = records
                .iter()
                .filter_map(|x| x.action_log_channel_id)
                .collect();

            for action_log_channel_id in channel_ids {
                let channel = ChannelId::from(action_log_channel_id as u64);
                let _ = channel
                    .send_message(
                        &ctx,
                        CreateMessage::new().content("📅 [System] Performing weekly reset.\n- Weekly Spar counts have been reset."),
                    )
                    .await;
            }

            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }
}
