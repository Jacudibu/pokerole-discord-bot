use crate::commands::autocompletion::autocomplete_wallet_name;
use crate::commands::wallet_commands::build_wallet_string;
use crate::commands::{Error, find_wallet};
use crate::shared::PoiseContext;
use crate::shared::errors::ParseError;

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

    let result = build_wallet_string(&ctx, wallet.id).await;
    if let Some(result) = result {
        ctx.reply(result.message).await?;
    } else {
        return Err(Box::new(ParseError::new(
            "Something just went horribly wrong. :D",
        )));
    }
    Ok(())
}
