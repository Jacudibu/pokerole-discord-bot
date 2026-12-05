use super::wallet_post::render_wallet;
use crate::autocompletion::autocomplete_wallet_name;
use crate::lookups::find_wallet;
use backend::errors::ParseError;
use backend::money::wallet_overview::{self, WalletOverviewError};
use pokerole_discord_bot::{Error, PoiseContext};

/// Have a look into a wallet.
#[poise::command(slash_command, guild_only)]
pub async fn wallet_info(
    ctx: PoiseContext<'_>,
    #[description = "What's the wallet's name?"]
    #[autocomplete = "autocomplete_wallet_name"]
    wallet: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let wallet = find_wallet(ctx.data(), guild_id, &wallet).await?;

    let overview = wallet_overview::get_wallet_overview(&ctx.data().database, wallet.id)
        .await
        .map_err(into_command_error)?;
    ctx.reply(render_wallet(&overview)).await?;
    Ok(())
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: WalletOverviewError) -> Error {
    match error {
        WalletOverviewError::NotFound { .. } => {
            ParseError::new("Unable to find this wallet.").into()
        }
        WalletOverviewError::Database(e) => e.into(),
    }
}
