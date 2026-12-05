//! `/potion`

use crate::autocompletion::autocomplete_potion;
use crate::game_data_lookup::GameDataLookup;
use game_data::emoji::POKE_COIN;
use game_data::potion::Potion;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// List potion effects and crafting recipes
#[poise::command(slash_command)]
pub async fn potion(
    ctx: PoiseContext<'_>,
    #[description = "Which item?"]
    #[rename = "name"]
    #[autocomplete = "autocomplete_potion"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(potion) = game_data.potions.get(&name.to_lowercase()) {
        ctx.say(render_potion(potion)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_potion(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_potion(potion: &Potion) -> String {
    let recipes: String = potion
        .recipes
        .iter()
        .map(|recipe| format!("- {}\n", recipe.replace(":poke_coin:", POKE_COIN)))
        .collect();

    format!(
        "### {}\n*{}*\n{}\n**Recipes**:\n{recipes}",
        potion.name, potion.description, potion.effect
    )
}

fn render_unknown_potion(name: &str) -> String {
    format!("Unable to find a potion named **{name}**, sorry!")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_recipes_as_list_with_coin_emoji() {
        let potion = Potion {
            name: "Potion".to_string(),
            description: "A bottle.".to_string(),
            effect: "Heals.".to_string(),
            recipes: vec!["Berry".to_string(), "5 :poke_coin:".to_string()],
        };

        assert_eq!(
            render_potion(&potion),
            format!("### Potion\n*A bottle.*\nHeals.\n**Recipes**:\n- Berry\n- 5 {POKE_COIN}\n")
        );
    }
}
