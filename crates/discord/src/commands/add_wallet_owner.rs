use super::MAX_WALLET_NAME_LENGTH;
use super::wallet_post::update_wallet_post;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{autocomplete_character_name, autocomplete_wallet_name};
use crate::input_validation::validate_user_input;
use crate::lookups::{ensure_guild_exists, find_character, find_wallet, send_error};
use backend::errors::ValidationError;
use backend::money::wallet_management::{self, AddWalletOwnerError};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Adds an existing character as owner for an existing wallet.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn add_wallet_owner(
    ctx: PoiseContext<'_>,
    #[description = "What's the wallet's name?"]
    #[autocomplete = "autocomplete_wallet_name"]
    wallet_name: String,
    #[autocomplete = "autocomplete_character_name"]
    #[description = "Which character should be added as owner?"]
    character_name: String,
) -> Result<(), Error> {
    if let Err(e) = validate_user_input(&wallet_name, MAX_WALLET_NAME_LENGTH) {
        return send_error(&ctx, e).await;
    }

    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    ensure_guild_exists(&ctx, guild_id as i64).await?;
    let character = find_character(ctx.data(), guild_id, &character_name).await?;
    let wallet = find_wallet(ctx.data(), guild_id, &wallet_name).await?;

    wallet_management::add_wallet_owner(&ctx.data().database, wallet.id, character.id)
        .await
        .map_err(|e| into_command_error(e, &character_name, &wallet_name))?;

    // The owner has been added, so a failed reply must not skip the log entry or the post update.
    let reply_result = ctx
        .send(
            CreateReply::default()
                .content(format!(
                    "Successfully added {character_name} as owner for {wallet_name}"
                ))
                .ephemeral(true),
        )
        .await
        .map(|_| ());
    log_action(
        &ActionType::WalletChange,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Added {character_name} as owner for {wallet_name}"),
    )
    .await;
    update_wallet_post(&ctx, wallet.id).await;
    reply_result?;
    Ok(())
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(
    error: AddWalletOwnerError,
    character_name: &str,
    wallet_name: &str,
) -> Error {
    match error {
        AddWalletOwnerError::AlreadyOwner => ValidationError::new(format!(
            "{character_name} already is an owner of {wallet_name}."
        ))
        .into(),
        AddWalletOwnerError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_already_owner() {
        let error = into_command_error(AddWalletOwnerError::AlreadyOwner, "Ash", "Team");

        assert_eq!("Ash already is an owner of Team.", error.to_string());
    }
}
