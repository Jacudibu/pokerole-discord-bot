use crate::dice_rolls::render_roll;
use crate::interactions::roll_again;
use backend::errors::ValidationError;
use backend::rolls::dice::{self, DEFAULT_CRIT_DIE_COUNT, DiceQuery};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::CreateActionRow;

/// Roll dice using a "1d6+4" style text query.
#[poise::command(slash_command)]
pub async fn r(
    ctx: PoiseContext<'_>,
    #[description = "1d6+5 will roll 1d6 and add 5."] query: String,
) -> Result<(), Error> {
    let query = dice::parse_query(&query).map_err(|e| ValidationError::new(e.to_string()))?;
    roll_and_reply(ctx, query).await
}

/// Roll dice by entering die amount, sides and flat addition manually.
#[poise::command(slash_command)]
pub async fn roll(
    ctx: PoiseContext<'_>,
    #[description = "How many dies?"]
    #[min = 1_u8]
    #[max = 100_u8]
    dice: Option<u8>,
    #[description = "How many sides?"]
    #[min = 2_u8]
    #[max = 100_u8]
    sides: Option<u8>,
    #[description = "Add a flat value to the result"]
    #[min = 0_u8]
    #[max = 100_u8]
    flat_addition: Option<u8>,
) -> Result<(), Error> {
    let query = DiceQuery::new(dice, sides, flat_addition, Some(DEFAULT_CRIT_DIE_COUNT));
    roll_and_reply(ctx, query).await
}

async fn roll_and_reply(ctx: PoiseContext<'_>, query: DiceQuery) -> Result<(), Error> {
    ctx.defer().await?;
    let result = query.roll(&mut rand::rng());
    let button = roll_again::button(&query);
    ctx.send(
        CreateReply::default()
            .content(render_roll(&result))
            .components(vec![CreateActionRow::Buttons(vec![button])]),
    )
    .await?;
    Ok(())
}
