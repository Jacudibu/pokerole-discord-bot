use super::MAX_WALLET_NAME_LENGTH;
use super::wallet_post::update_wallet_post;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::autocomplete_wallet_name;
use crate::input_validation::validate_user_input;
use crate::lookups::{find_wallet, send_error};
use backend::errors::ValidationError;
use backend::money::wallet_management::{self, RenameWalletError};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Update wallet data. All arguments are optional.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn edit_wallet(
    ctx: PoiseContext<'_>,
    #[description = "Which wallet?"]
    #[autocomplete = "autocomplete_wallet_name"]
    wallet: String,
    #[description = "Change the name?"] name: Option<String>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let wallet = find_wallet(ctx.data(), guild_id, &wallet).await?;

    let Some(name) = name else {
        return send_error(&ctx, "No changes requested, aborting.").await;
    };
    if let Err(e) = validate_user_input(&name, MAX_WALLET_NAME_LENGTH) {
        return send_error(&ctx, e).await;
    }
    wallet_management::rename_wallet(&ctx.data().database, wallet.id, &name)
        .await
        .map_err(|e| into_command_error(e, &name))?;
    let change = format!("name to {name}");

    // The wallet has been renamed, so a failed reply must not skip the post update or the log.
    let reply_result = ctx
        .send(
            CreateReply::default()
                .content(format!("Updated {}'s {change}.", wallet.name))
                .ephemeral(true),
        )
        .await
        .map(|_| ());
    update_wallet_post(&ctx, wallet.id).await;
    log_action(
        &ActionType::WalletEdit,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Set {}'s {change}.", wallet.name),
    )
    .await;
    reply_result?;
    Ok(())
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: RenameWalletError, name: &str) -> Error {
    match error {
        RenameWalletError::NameTaken => ValidationError::new(format!(
            "A wallet named {name} already exists on this server."
        ))
        .into(),
        RenameWalletError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_name_taken() {
        let error = into_command_error(RenameWalletError::NameTaken, "Team");

        assert_eq!(
            "A wallet named Team already exists on this server.",
            error.to_string()
        );
    }
}
