pub use backend::character::level::{
    calculate_current_experience, calculate_level_from_experience,
};

use crate::shared::game_data::GameData;
use crate::shared::game_data::parser::custom_data::PokemonSpeciesId;
use crate::shared::game_data::pokemon::Pokemon;
use backend::character::stats as character_stats;

pub fn calculate_available_combat_points(level: i64) -> i64 {
    character_stats::available_combat_points(level)
}

const STAGE1_EVOLUTION_LEVEL_THRESHOLD: i64 = 3;
const STAGE2_EVOLUTION_LEVEL_THRESHOLD: i64 = 6;

pub fn get_usual_evolution_stage_for_level<'a>(
    level: i64,
    pokemon: &'a Pokemon,
    game_data: &'a GameData,
    stat_override: Option<i64>,
) -> &'a Pokemon {
    if let Some(stat_override) = stat_override {
        let api_id = PokemonSpeciesId(stat_override as u16);
        return game_data.pokemon_by_database_id.get(&api_id).unwrap();
    }

    if pokemon.evolves_from.is_none() {
        return pokemon;
    }
    let evolves_from = pokemon.evolves_from.unwrap();

    if level >= STAGE2_EVOLUTION_LEVEL_THRESHOLD {
        return pokemon;
    }

    let pre_evolution = game_data
        .pokemon_by_database_id
        .get(&evolves_from)
        .expect("Pre-Evolutions should be implemented!");

    if pre_evolution.evolves_from.is_none() {
        // Confirmed one stage evo
        return if level >= STAGE1_EVOLUTION_LEVEL_THRESHOLD {
            pokemon
        } else {
            pre_evolution
        };
    }

    // Confirmed two stage evo
    if level >= STAGE1_EVOLUTION_LEVEL_THRESHOLD {
        return pre_evolution;
    }

    // Confirmed first stage stats
    game_data
        .pokemon_by_database_id
        .get(&pre_evolution.evolves_from.unwrap())
        .expect("Pre-Evolutions should be implemented!")
}

/// The form of a species which the stats of a character of the given level are based on.
pub fn stats_form_of_species(
    game_data: &GameData,
    species_api_id: i64,
    level: i64,
    stat_override: Option<i64>,
) -> &Pokemon {
    let pokemon = game_data
        .pokemon_by_database_id
        .get(&PokemonSpeciesId(
            species_api_id
                .try_into()
                .expect("Should always be in valid range."),
        ))
        .expect("All Pokèmon inside the Database should have a valid API ID assigned.");

    get_usual_evolution_stage_for_level(level, pokemon, game_data, stat_override)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::enums::MysteryDungeonRank;

    /// The backend works out the social points without knowing about ranks.
    #[test]
    fn social_points_match_the_ranks() {
        for level in 1..=60_i64 {
            assert_eq!(
                MysteryDungeonRank::from_level(level as u8).social_stat_points() as i64,
                character_stats::available_social_points(level),
                "level {level}"
            );
        }
    }
}
