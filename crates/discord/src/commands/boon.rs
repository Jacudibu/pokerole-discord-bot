//! `/boon`, only registered on the CoC server

use crate::autocompletion::autocomplete_coc_boon;
use crate::game_data_lookup::GameDataLookup;
use game_data::coc_boon::CocBoon;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display a Boon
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
        ctx.say(render_boon(boon)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_boon(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_boon(boon: &CocBoon) -> String {
    // The space after the name is kept from the previous output.
    format!(
        "### {} \n{}\n*{}*",
        boon.name, boon.effect, boon.description
    )
}

fn render_unknown_boon(name: &str) -> String {
    format!(
        "Unable to find a boon named **{name}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_name_effect_and_description() {
        let boon = CocBoon {
            name: "Lucky".to_string(),
            description: "Fortune smiles.".to_string(),
            effect: "Reroll a die.".to_string(),
        };

        assert_eq!(
            render_boon(&boon),
            "### Lucky \nReroll a die.\n*Fortune smiles.*"
        );
    }
}
