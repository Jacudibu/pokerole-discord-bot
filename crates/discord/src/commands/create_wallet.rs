use super::MAX_WALLET_NAME_LENGTH;
use super::wallet_post::update_wallet_post;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::input_validation::validate_user_input;
use crate::lookups::{ensure_guild_exists, send_error};
use backend::errors::ValidationError;
use backend::money::wallet_management::{self, CreateWalletError, CreateWalletRequest};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::CreateMessage;

/// Create a new wallet within the database.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_wallet(
    ctx: PoiseContext<'_>,
    #[description = "What name should we use?"] name: String,
) -> Result<(), Error> {
    if let Err(e) = validate_user_input(&name, MAX_WALLET_NAME_LENGTH) {
        return send_error(&ctx, e).await;
    }

    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;
    ensure_guild_exists(&ctx, guild_id).await?;

    let message = ctx
        .channel_id()
        .send_message(
            ctx,
            CreateMessage::new().content(
                "[Placeholder. This should get replaced or deleted within a couple seconds.]",
            ),
        )
        .await?;

    let request = CreateWalletRequest {
        guild_id,
        name: name.clone(),
        post_channel_id: message.channel_id.get() as i64,
        post_message_id: message.id.get() as i64,
    };
    let now = ctx.created_at().unix_timestamp();
    let wallet_id = match wallet_management::create_wallet(&ctx.data().database, request, now).await
    {
        Ok(id) => id,
        Err(e) => {
            // A failed cleanup must not hide why the wallet wasn't created.
            if let Err(delete_error) = message.delete(ctx).await {
                log::warn!("Failed to delete wallet placeholder: {delete_error}");
            }
            return Err(into_command_error(e));
        }
    };

    // The wallet exists, so a failed reply must not skip the post update or the log entry.
    let reply_result = ctx
        .send(
            CreateReply::default()
                .content("Wallet has been successfully created!")
                .ephemeral(true),
        )
        .await
        .map(|_| ());
    update_wallet_post(&ctx, wallet_id).await;
    log_action(
        &ActionType::GuildSetup,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Created a wallet for {name}."),
    )
    .await;
    reply_result?;
    Ok(())
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: CreateWalletError) -> Error {
    match error {
        CreateWalletError::NameTaken => {
            ValidationError::new("A wallet with this name already exists on this server.").into()
        }
        CreateWalletError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_name_taken() {
        assert_eq!(
            "A wallet with this name already exists on this server.",
            into_command_error(CreateWalletError::NameTaken).to_string()
        );
    }
}
