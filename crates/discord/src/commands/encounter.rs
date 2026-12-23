//! `/encounter`

use crate::autocompletion::autocomplete_pokemon;
use crate::game_data_lookup::GameDataLookup;
use crate::lookups::pokemon_from_autocomplete_string;
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::character::limit_breaks::{LimitBreakRule, load_limit_break_rule};
use backend::encounter::{WildPokemon, generate_encounter};
use game_data::GameData;
use game_data::enums::Stat;
use game_data::pokemon::Pokemon;

/// Encounter some wild Pokémon!
#[poise::command(slash_command)]
pub async fn encounter(
    ctx: PoiseContext<'_>,
    #[description = "Which Pokemon?"]
    #[autocomplete = "autocomplete_pokemon"]
    pokemon: String,
    #[min = 1_u8]
    #[max = 100_u8]
    #[description = "Of which level?"]
    level: u8,
    #[min = 1_u8]
    #[max = 5_u8]
    #[description = "How many? Defaults to 1."]
    amount: Option<u8>,
) -> Result<(), Error> {
    let pokemon = pokemon_from_autocomplete_string(&ctx, &pokemon).await?;
    let game_data = ctx.data().game.get_by_context(&ctx).await;
    let limit_break_rule = match ctx.guild_id() {
        Some(guild_id) => {
            load_limit_break_rule(&ctx.data().database, guild_id.get() as i64).await?
        }
        None => LimitBreakRule::default(),
    };
    let encounter = generate_encounter(
        pokemon,
        level,
        amount.unwrap_or(1),
        limit_break_rule,
        &mut rand::rng(),
    );
    for wild in encounter {
        for part in split_long_messages(render_wild_pokemon(&wild, pokemon, game_data)) {
            ctx.say(part).await?;
        }
    }

    Ok(())
}

fn render_wild_pokemon(wild: &WildPokemon, pokemon: &Pokemon, data: &GameData) -> String {
    let mut result = std::format!(
        "{} ({}) | **Lv.{} ({})**\n",
        wild.name,
        wild.gender,
        wild.level,
        wild.rank.emoji_string()
    );
    if let Some(type2) = wild.types.type2 {
        result.push_str(std::format!("**Types**: {} / {}\n", wild.types.type1, type2).as_str());
    } else {
        result.push_str(std::format!("**Type**: {}\n", wild.types.type1).as_str());
    }
    result.push_str(
        std::format!(
            "```
HP: {}  |  Def: {:.0}  |  SpDef: {:.0}
STR: {:>2} / {:>2}      Tough:  {} / 5
DEX: {:>2} / {:>2}      Cool:   {} / 5
VIT: {:>2} / {:>2}      Beauty: {} / 5
SPE: {:>2} / {:>2}      Clever: {} / 5
INS: {:>2} / {:>2}      Cute:   {} / 5
```",
            (wild.vitality + pokemon.base_hp) * 2,
            (wild.vitality as f32 * 0.5).ceil(),
            (wild.insight as f32 * 0.5).ceil(),
            wild.strength,
            pokemon.strength.max,
            wild.social.tough,
            wild.dexterity,
            pokemon.dexterity.max,
            wild.social.cool,
            wild.vitality,
            pokemon.vitality.max,
            wild.social.beauty,
            wild.special,
            pokemon.special.max,
            wild.social.clever,
            wild.insight,
            pokemon.insight.max,
            wild.social.cute,
        )
        .as_str(),
    );
    if let Some(ability) = data.abilities.get(&wild.ability.to_lowercase()) {
        result.push_str(
            std::format!("**Ability**: {}\n*{}*\n", ability.name, ability.effect).as_str(),
        );
    } else {
        result.push_str(std::format!("**Ability**: {}\n*Not Found!*\n", wild.ability).as_str());
    }

    result.push_str("## Moves\n");
    for move_name in &wild.moves {
        let move_name = move_name
            .trim_end_matches('¹')
            .trim_end_matches('²')
            .to_lowercase();
        if let Some(m) = data.moves.get(&move_name) {
            result.push_str(
                std::format!(
                    "**{}** – {} | {} | {}\n",
                    m.name,
                    m.typing,
                    m.category,
                    m.target
                )
                .as_str(),
            );
            if m.damage1.unwrap_or(Stat::Strength) == Stat::Copy {
                result.push_str("ACC: **Copy** | DMG: **Copy** \n");
            } else {
                let accuracy = wild.calculate_accuracy(m);
                let damage = wild.calculate_damage(m);
                if damage > 0 {
                    if m.typing.has_stab(&Some(wild.types.type1))
                        || m.typing.has_stab(&wild.types.type2)
                    {
                        result.push_str(
                            std::format!("ACC: **{}** | DMG: **{} + STAB**\n", accuracy, damage)
                                .as_str(),
                        );
                    } else {
                        result.push_str(
                            std::format!("ACC: **{}** | DMG: **{}**\n", accuracy, damage).as_str(),
                        );
                    }
                } else {
                    result.push_str(std::format!("ACC: **{}**\n", accuracy).as_str());
                }
            }
            if let Some(effect) = &m.effect {
                result.push_str(effect.as_str());
                result.push_str("\n\n");
            } else {
                result.push('\n');
            }
        } else {
            result.push_str(std::format!("**{}** – Not Found! :(\n", move_name,).as_str());
        }
    }

    result
}
