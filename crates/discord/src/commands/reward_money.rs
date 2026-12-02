use super::reward_currency::execute_reward;
use backend::money::reward::CurrencySelection;
use pokerole_discord_bot::{Error, PoiseContext, autocomplete_character_name, parse_variadic_args};

/// Reward players with the default currency of this server.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_money(
    ctx: PoiseContext<'_>,
    amount: i16,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let names = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );
    execute_reward(&ctx, CurrencySelection::GuildDefault, amount, names).await
}
