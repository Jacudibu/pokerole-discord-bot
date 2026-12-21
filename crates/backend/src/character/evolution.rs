//! Which form of a species the stats of a character are based on.

use crate::character::level::calculate_level_from_experience;
use game_data::GameData;
use game_data::parser::custom_data::PokemonSpeciesId;
use game_data::pokemon::Pokemon;

const STAGE1_EVOLUTION_LEVEL_THRESHOLD: i64 = 3;
const STAGE2_EVOLUTION_LEVEL_THRESHOLD: i64 = 6;

/// The form of `pokemon` whose stats a character of this level uses, or the `stat_override`.
///
/// Forms missing from the game data are skipped instead of failing, as this also runs in
/// background tasks: an unknown override is ignored, and a missing pre-evolution means the
/// character uses the latest form that is known.
pub fn get_usual_evolution_stage_for_level<'a>(
    level: i64,
    pokemon: &'a Pokemon,
    game_data: &'a GameData,
    stat_override: Option<i64>,
) -> &'a Pokemon {
    let find = |id: PokemonSpeciesId| game_data.pokemon_by_database_id.get(&id);

    if let Some(override_form) = stat_override
        .and_then(|id| u16::try_from(id).ok())
        .and_then(|id| find(PokemonSpeciesId(id)))
    {
        return override_form;
    }

    if level >= STAGE2_EVOLUTION_LEVEL_THRESHOLD {
        return pokemon;
    }
    let Some(pre_evolution) = pokemon.evolves_from.and_then(find) else {
        return pokemon;
    };

    let Some(first_stage) = pre_evolution.evolves_from.and_then(find) else {
        // One stage evolution, or the first stage is unknown.
        return if level >= STAGE1_EVOLUTION_LEVEL_THRESHOLD {
            pokemon
        } else {
            pre_evolution
        };
    };

    // Two stage evolution
    if level >= STAGE1_EVOLUTION_LEVEL_THRESHOLD {
        pre_evolution
    } else {
        first_stage
    }
}

/// The form of a species which the stats of a character with this much experience are based on.
/// `None` if the species is not part of the game data.
/// Other missing forms are skipped, see [get_usual_evolution_stage_for_level].
pub fn stats_form_for_experience(
    game_data: &GameData,
    species_api_id: i64,
    experience: i64,
    stat_override: Option<i64>,
) -> Option<&Pokemon> {
    let species_id = PokemonSpeciesId(u16::try_from(species_api_id).ok()?);
    let pokemon = game_data.pokemon_by_database_id.get(&species_id)?;
    Some(get_usual_evolution_stage_for_level(
        calculate_level_from_experience(experience),
        pokemon,
        game_data,
        stat_override,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_data::enums::PokemonType;
    use game_data::pokemon::{DataSource, Height, LearnablePokemonMoves, PokemonStat, Weight};
    use game_data::pokemon_abilities::PokemonAbilities;
    use game_data::pokemon_types::PokemonTypes;

    const BULBASAUR: u16 = 1;
    const IVYSAUR: u16 = 2;
    const VENUSAUR: u16 = 3;
    const PIKACHU: u16 = 25;
    const RAICHU: u16 = 26;

    fn stat() -> PokemonStat {
        PokemonStat { min: 1, max: 5 }
    }

    fn pokemon(id: u16, evolves_from: Option<u16>) -> Pokemon {
        Pokemon {
            number: Some(id),
            species_id: PokemonSpeciesId(id),
            is_custom: false,
            data_source: DataSource::PokeRole,
            species_data: None,
            regional_variant: None,
            evolves_from: evolves_from.map(PokemonSpeciesId),
            api_issue: None,
            name: id.to_string(),
            types: PokemonTypes {
                type1: PokemonType::Normal,
                type2: None,
            },
            base_hp: 4,
            strength: stat(),
            dexterity: stat(),
            vitality: stat(),
            special: stat(),
            insight: stat(),
            abilities: PokemonAbilities {
                ability1: String::new(),
                ability2: None,
                hidden_ability: None,
                event_abilities: None,
            },
            height: Height {
                meters: 1.0,
                feet: 3.0,
            },
            weight: Weight {
                kilograms: 1.0,
                pounds: 2.0,
            },
            moves: LearnablePokemonMoves {
                by_pokerole_rank: Vec::new(),
                by_level_up: Vec::new(),
                by_machine: Vec::new(),
                by_tutor: Vec::new(),
                by_egg: Vec::new(),
            },
        }
    }

    fn game_data(pokemon: Vec<Pokemon>) -> GameData {
        GameData {
            pokemon_by_database_id: pokemon.into_iter().map(|x| (x.species_id, x)).collect(),
            ..GameData::default()
        }
    }

    fn form(data: &GameData, species: u16, level: i64, stat_override: Option<i64>) -> u16 {
        let pokemon = &data.pokemon_by_database_id[&PokemonSpeciesId(species)];
        get_usual_evolution_stage_for_level(level, pokemon, data, stat_override)
            .species_id
            .0
    }

    #[test]
    fn two_stage_evolutions_use_the_form_of_their_level() {
        let data = game_data(vec![
            pokemon(BULBASAUR, None),
            pokemon(IVYSAUR, Some(BULBASAUR)),
            pokemon(VENUSAUR, Some(IVYSAUR)),
        ]);

        assert_eq!(BULBASAUR, form(&data, VENUSAUR, 1, None));
        assert_eq!(IVYSAUR, form(&data, VENUSAUR, 3, None));
        assert_eq!(VENUSAUR, form(&data, VENUSAUR, 6, None));
    }

    #[test]
    fn one_stage_evolutions_use_the_form_of_their_level() {
        let data = game_data(vec![pokemon(PIKACHU, None), pokemon(RAICHU, Some(PIKACHU))]);

        assert_eq!(PIKACHU, form(&data, RAICHU, 2, None));
        assert_eq!(RAICHU, form(&data, RAICHU, 3, None));
    }

    #[test]
    fn a_known_override_wins() {
        let data = game_data(vec![pokemon(PIKACHU, None), pokemon(RAICHU, Some(PIKACHU))]);

        assert_eq!(RAICHU, form(&data, PIKACHU, 1, Some(i64::from(RAICHU))));
    }

    #[test]
    fn an_unknown_override_is_ignored() {
        let data = game_data(vec![pokemon(PIKACHU, None), pokemon(RAICHU, Some(PIKACHU))]);

        assert_eq!(PIKACHU, form(&data, RAICHU, 1, Some(9999)));
    }

    #[test]
    fn missing_pre_evolutions_fall_back_to_the_latest_known_form() {
        let only_venusaur = game_data(vec![pokemon(VENUSAUR, Some(IVYSAUR))]);
        assert_eq!(VENUSAUR, form(&only_venusaur, VENUSAUR, 1, None));

        let no_bulbasaur = game_data(vec![
            pokemon(IVYSAUR, Some(BULBASAUR)),
            pokemon(VENUSAUR, Some(IVYSAUR)),
        ]);
        assert_eq!(IVYSAUR, form(&no_bulbasaur, VENUSAUR, 1, None));
    }
}
