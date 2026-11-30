use crate::Error;
use crate::commands::autocompletion::{autocomplete_character_name, autocomplete_currency_name};
use crate::commands::{parse_character_names, parse_variadic_args};
use crate::shared::action_log::{ActionType, LogActionArguments, log_action_or_warn};
use crate::shared::character::update_character_post_with_poise_context;
use crate::shared::persistence::CurrencyEntity;
use crate::shared::{PoiseContext, persistence};

/// Reward players with a currency of your choosing.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_currency(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_currency_name"] currency: String,
    amount: i16,
    #[autocomplete = "autocomplete_character_name"] character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().expect("Command is guild_only!").get() as i64;
    let currency = persistence::get_currency(&ctx.data().database, guild_id, &currency).await?;

    let character_names = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );

    execute_reward_currency(&ctx, amount, guild_id, currency, character_names).await
}

pub async fn execute_reward_currency(
    ctx: &PoiseContext<'_>,
    amount: i16,
    guild_id: i64,
    currency: CurrencyEntity,
    character_names: Vec<String>,
) -> Result<(), Error> {
    ctx.defer().await?;
    let characters = parse_character_names(ctx, guild_id as u64, &character_names).await?;

    let mut tx = ctx.data().database.begin().await?;

    for character in &characters {
        let current_amount =
            persistence::get_currency_character_amount(&mut tx, currency.id, character.id).await?;
        let target_amount = current_amount + amount as i64;
        persistence::set_currency_character_amount(
            &mut tx,
            currency.id,
            character.id,
            current_amount,
            target_amount,
        )
        .await?;
    }

    tx.commit().await?;

    let message = format!(
        "{} received {amount} {}{}!",
        character_names.join(", "),
        currency.emoji,
        currency.name,
    );

    log_action_or_warn(
        &ActionType::Reward,
        LogActionArguments::triggered_by_user(ctx),
        &message,
    )
    .await;

    let reply_result = ctx.reply(message).await.map(|_| ());

    for x in &characters {
        update_character_post_with_poise_context(ctx, x.id).await;
    }

    reply_result?;
    Ok(())
}
