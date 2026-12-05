pub use backend::character::level::{
    calculate_current_experience, calculate_level_from_experience,
};

pub use backend::character::evolution::get_usual_evolution_stage_for_level;
use backend::character::stats as character_stats;
use game_data::GameData;
use game_data::parser::custom_data::PokemonSpeciesId;
use game_data::pokemon::Pokemon;

pub fn calculate_available_combat_points(level: i64) -> i64 {
    character_stats::available_combat_points(level)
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
