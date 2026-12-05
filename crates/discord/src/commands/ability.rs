//! `/ability`, and the ability list of a Pokémon

use crate::autocompletion::autocomplete_ability;
use crate::game_data_lookup::GameDataLookup;
use game_data::ability::Ability;
use game_data::pokemon_abilities::PokemonAbilities;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use std::collections::HashMap;

/// Display an Ability
#[poise::command(slash_command)]
pub async fn ability(
    ctx: PoiseContext<'_>,
    #[description = "Which ability?"]
    #[rename = "ability"]
    #[autocomplete = "autocomplete_ability"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(ability) = game_data.abilities.get(&name.to_lowercase()) {
        ctx.say(render_ability(ability, "")).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_ability(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_ability(ability: &Ability, suffix: &str) -> String {
    format!(
        "### {} {}\n{}\n*{}*",
        ability.name, suffix, ability.effect, ability.description
    )
}

/// All abilities of one Pokémon, marking the hidden and event ones.
pub fn render_ability_list(
    pokemon_abilities: &PokemonAbilities,
    pokemon_emoji: &str,
    pokemon_name: &str,
    abilities: &HashMap<String, Ability>,
) -> String {
    let entries = [
        (Some(&pokemon_abilities.ability1), ""),
        (pokemon_abilities.ability2.as_ref(), ""),
        (pokemon_abilities.hidden_ability.as_ref(), "(Hidden)"),
        (
            pokemon_abilities.event_abilities.as_ref(),
            "(Event / Hidden)",
        ),
    ];

    let mut result = format!("## {pokemon_emoji}{pokemon_name} Abilities\n");
    for (name, suffix) in entries {
        let Some(name) = name else {
            continue;
        };
        match abilities.get(&name.to_lowercase()) {
            Some(ability) => {
                result.push_str(&render_ability(ability, suffix));
                result.push('\n');
            }
            None => result.push_str(&format!("### {name} {suffix}\nNot implemented. :(\n")),
        }
    }

    result
}

fn render_unknown_ability(name: &str) -> String {
    format!(
        "Unable to find an ability named **{name}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overgrow() -> Ability {
        Ability {
            name: "Overgrow".to_string(),
            description: "Grows.".to_string(),
            effect: "Stronger grass moves.".to_string(),
        }
    }

    #[test]
    fn renders_name_effect_and_description() {
        assert_eq!(
            render_ability(&overgrow(), "(Hidden)"),
            "### Overgrow (Hidden)\nStronger grass moves.\n*Grows.*"
        );
    }

    #[test]
    fn list_marks_hidden_and_missing_abilities() {
        let pokemon_abilities = PokemonAbilities {
            ability1: "Overgrow".to_string(),
            ability2: None,
            hidden_ability: Some("Chlorophyll".to_string()),
            event_abilities: None,
        };
        let abilities = HashMap::from([("overgrow".to_string(), overgrow())]);

        assert_eq!(
            render_ability_list(&pokemon_abilities, "", "Bulbasaur", &abilities),
            "## Bulbasaur Abilities\n### Overgrow \nStronger grass moves.\n*Grows.*\n### Chlorophyll (Hidden)\nNot implemented. :(\n"
        );
    }
}
