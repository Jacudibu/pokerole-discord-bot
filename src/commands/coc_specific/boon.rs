use crate::Error;
use crate::commands::autocompletion::autocomplete_coc_boon;
use crate::shared::PoiseContext;
use crate::shared::game_data_lookup::GameDataLookup;
use poise::CreateReply;

/// Display an Boon
#[poise::command(slash_command)]
pub async fn boon(
    ctx: PoiseContext<'_>,
    #[description = "Which boon?"]
    #[rename = "boon"]
    #[autocomplete = "autocomplete_coc_boon"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(boon) = game_data.coc_boons.get(&name.to_lowercase()) {
        ctx.say(boon.build_string("")).await?;
    } else {
        ctx.send(CreateReply::default()
            .content(std::format!("Unable to find a boon named **{}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?", name))
            .ephemeral(true)
        ).await?;
    }

    Ok(())
}
