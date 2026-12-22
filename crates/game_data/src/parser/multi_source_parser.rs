use crate::ability::Ability;
use crate::item::Item;
use crate::r#move::Move;
use crate::nature::Nature;
use crate::parser::custom_data::PokemonSpeciesId;
use crate::parser::custom_data::custom_ability::CustomAbility;
use crate::parser::custom_data::custom_item::CustomItem;
use crate::parser::custom_data::custom_move::CustomMove;
use crate::parser::custom_data::custom_pokemon::CustomPokemon;
use crate::parser::custom_data::custom_potion::CustomPotion;
use crate::parser::custom_data::custom_status_effect::CustomStatusEffect;
use crate::parser::custom_data::custom_weather::CustomWeather;
use crate::parser::issue_handler::{IssueHandler, IssueStorage};
use crate::parser::{custom_data, custom_dataset_parser};
use crate::pokemon::{ApiIssueType, DataSource, LearnablePokemonMoves, Pokemon};
use crate::pokemon_api::pokemon_api_parser;
use crate::pokemon_api::pokemon_api_parser::PokemonApiData;
use crate::pokerole_data::parser::PokeroleDataBundle;
use crate::potion::Potion;
use crate::status_effect::StatusEffect;
use crate::weather::Weather;
use crate::{BASE_DATA_ID, GameData, MultiSourceGameData, pokerole_data};
use log::{error, warn};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Where to find the data repositories.
pub struct DataPaths {
    /// Has to end with a path separator.
    pub pokemon_api: String,
    pub pokerole_data: PathBuf,
    pub custom_data: PathBuf,
}

pub fn parse_data(paths: &DataPaths) -> MultiSourceGameData {
    let pokerole_api_path = paths.pokemon_api.clone();
    let pokerole_data_path = paths.pokerole_data.as_path();
    let custom_data_path = paths.custom_data.as_path();

    let type_efficiency = pokemon_api_parser::parse_type_efficacy(pokerole_api_path.clone());
    let pokemon_api_data = pokemon_api_parser::parse_pokemon_api(pokerole_api_path);
    let pokerole_data = pokerole_data::parser::parse(pokerole_data_path);
    let (custom_base_data, mut issues) =
        custom_data::parser::parse(custom_data_path.join("base_data").as_path());

    let (move_names, move_hash_map) =
        parse_moves(&pokerole_data, custom_base_data.moves, &mut issues);

    let (nature_names, nature_hash_map) = parse_natures(&pokerole_data);
    let (ability_names, ability_hash_map) =
        parse_abilities(&pokerole_data, custom_base_data.abilities);
    let (weather_names, weather_hash_map) = parse_weather(custom_base_data.weather);
    let (pokemon_names, pokemon_hash_map, pokemon_by_database_id_hash_map) = parse_pokemon(
        &pokemon_api_data,
        &pokerole_data,
        custom_base_data.pokemon,
        &mut issues,
    );
    let (status_names, status_hash_map) = parse_status_effects(custom_base_data.status_effects);
    let (item_names, item_hash_map) =
        parse_items(pokerole_data, custom_base_data.items, &mut issues);
    let (potion_names, potion_hash_map) = parse_potions(custom_base_data.potions);

    let base_data = GameData {
        id: BASE_DATA_ID,
        name: "Base Data".into(),
        abilities: ability_hash_map,
        ability_names,
        potions: potion_hash_map,
        potion_names,
        items: item_hash_map,
        item_names,
        moves: move_hash_map,
        move_names,
        natures: nature_hash_map,
        nature_names,
        pokemon: pokemon_hash_map,
        pokemon_by_database_id: pokemon_by_database_id_hash_map,
        pokemon_names,
        status_effects: status_hash_map,
        status_effects_names: status_names,
        weather: weather_hash_map,
        weather_names,
        coc_boons: HashMap::default(),
        coc_boon_names: Vec::default(),
        issues: issues.into_option(),
    };

    let custom_data = custom_dataset_parser::parse(custom_data_path, &base_data, &pokemon_api_data);

    MultiSourceGameData {
        custom_data: Arc::new(custom_data),
        base_data: Arc::new(base_data),
        type_efficiency: Arc::new(type_efficiency),
    }
}

fn parse_items(
    pokerole_data: PokeroleDataBundle,
    custom_items: Vec<CustomItem>,
    issues: &mut IssueStorage,
) -> (Vec<String>, HashMap<String, Item>) {
    let mut item_names = Vec::default();
    let mut item_hash_map = HashMap::default();
    for x in pokerole_data.items {
        item_names.push(x.name.clone());
        item_hash_map.insert(x.name.to_lowercase(), Item::from_pokerole(x));
    }

    for x in custom_items {
        if !item_names.contains(&x.name) {
            item_names.push(x.name.clone());
        }

        let name = x.name.clone();
        match Item::from_custom_data(x) {
            Ok(item) => {
                item_hash_map.insert(name.to_lowercase(), item);
            }
            Err(e) => issues.handle_issue(format!("Unable to parse item {name}: {e}")),
        }
    }

    (item_names, item_hash_map)
}

fn parse_potions(custom_potions: Vec<CustomPotion>) -> (Vec<String>, HashMap<String, Potion>) {
    let mut potion_names = Vec::default();
    let mut potion_hash_map = HashMap::default();
    for x in custom_potions {
        if !potion_names.contains(&x.name) {
            potion_names.push(x.name.clone());
        }

        potion_hash_map.insert(x.name.to_lowercase(), Potion::from_custom_data(x));
    }

    (potion_names, potion_hash_map)
}

fn parse_status_effects(
    custom_data: Vec<CustomStatusEffect>,
) -> (Vec<String>, HashMap<String, StatusEffect>) {
    let mut status_names = Vec::default();
    let mut status_hash_map = HashMap::default();
    for x in custom_data {
        status_names.push(x.name.clone());
        status_hash_map.insert(x.name.to_lowercase(), StatusEffect::from_custom_data(x));
    }

    (status_names, status_hash_map)
}

fn parse_pokemon(
    pokemon_api_data: &HashMap<String, PokemonApiData>,
    pokerole_data: &PokeroleDataBundle,
    custom_pokemon: Vec<CustomPokemon>,
    issues: &mut IssueStorage,
) -> (
    Vec<String>,
    HashMap<String, Pokemon>,
    HashMap<PokemonSpeciesId, Pokemon>,
) {
    let mut pokemon_names = Vec::default();
    let mut parsed_pokemon = Vec::default();
    let mut learnable_moves_by_api_id: HashMap<PokemonSpeciesId, LearnablePokemonMoves> =
        HashMap::default();

    for x in &pokerole_data.pokemon {
        if x.number == 0 {
            // Skip the egg!
            continue;
        }
        if x.name == "Meowstic" {
            // Custom overrides for male & female variations
            continue;
        }
        if x.name.contains("Mega ") {
            // Our Mega Evolutions are fully customized.
            continue;
        }
        pokemon_names.push(x.name.clone());

        let pokemon = Pokemon::from_pokerole_data(x, pokemon_api_data);
        learnable_moves_by_api_id.insert(pokemon.species_id, pokemon.moves.clone());
        parsed_pokemon.push(pokemon);
    }

    for x in custom_pokemon {
        match Pokemon::from_custom_data(&x, pokemon_api_data) {
            Ok(pokemon) => {
                if !pokemon_names.contains(&x.name) {
                    pokemon_names.push(x.name);
                }

                learnable_moves_by_api_id.insert(pokemon.species_id, pokemon.moves.clone());
                parsed_pokemon.push(pokemon);
            }
            Err(e) => issues.handle_issue(format!("Unable to parse Pokémon {}: {e}", x.name)),
        }
    }

    parsed_pokemon.sort_by_key(|a| a.species_id.0);
    for x in &mut parsed_pokemon {
        if let Some(pre_evo_id) = x.evolves_from {
            let opt = learnable_moves_by_api_id.get(&pre_evo_id);
            if let Some(base_moves) = opt {
                x.add_pre_evo_moves(base_moves);
            } else {
                warn!(
                    "No moves found for {}'s pre-evo ID {}",
                    x.name, pre_evo_id.0
                )
            }
        }

        learnable_moves_by_api_id.insert(x.species_id, x.moves.clone());
    }

    let mut pokemon_hash_map = HashMap::default();
    for x in &parsed_pokemon {
        pokemon_hash_map.insert(x.name.to_lowercase(), x.clone());
    }

    let mut pokemon_by_database_id_hash_map: HashMap<PokemonSpeciesId, Pokemon> =
        HashMap::default();
    for x in parsed_pokemon {
        if let Some(already_added_poke) = pokemon_by_database_id_hash_map.get(&x.species_id)
            && x.data_source != DataSource::Custom
            && !x.name.starts_with("Rotom")
            && (already_added_poke.api_issue.is_none()
                || already_added_poke.api_issue.unwrap() != ApiIssueType::IsLegendary)
        {
            error!(
                "Duplicate Species IDs discovered: {}({}) <-> {}({})",
                already_added_poke.name, already_added_poke.species_id.0, x.name, x.species_id.0
            );
        }
        pokemon_by_database_id_hash_map.insert(x.species_id, x);
    }

    (
        pokemon_names,
        pokemon_hash_map,
        pokemon_by_database_id_hash_map,
    )
}

fn parse_moves(
    pokerole_data: &PokeroleDataBundle,
    custom_moves: Vec<CustomMove>,
    issues: &mut IssueStorage,
) -> (Vec<String>, HashMap<String, Move>) {
    let mut move_names = Vec::default();
    let mut move_hash_map = HashMap::default();
    for x in &pokerole_data.moves {
        move_names.push(x.name.clone());
        match Move::from_pokerole(x) {
            Ok(poke_move) => {
                move_hash_map.insert(x.name.to_lowercase(), poke_move);
            }
            Err(e) => issues.handle_issue(format!("Unable to parse move {}: {e}", x.name)),
        }
    }

    for x in custom_moves {
        if !move_names.contains(&x.name) {
            move_names.push(x.name.clone());
        }

        let name = x.name.clone();
        match Move::from_custom_data(x) {
            Ok(poke_move) => {
                move_hash_map.insert(name.to_lowercase(), poke_move);
            }
            Err(e) => issues.handle_issue(format!("Unable to parse move {name}: {e}")),
        }
    }

    (move_names, move_hash_map)
}

fn parse_weather(custom_weather: Vec<CustomWeather>) -> (Vec<String>, HashMap<String, Weather>) {
    let mut weather_names = Vec::default();
    let mut weather_hash_map = HashMap::default();
    for x in custom_weather {
        weather_names.push(x.name.clone());
        weather_hash_map.insert(x.name.to_lowercase(), Weather::from_custom_data(x));
    }

    (weather_names, weather_hash_map)
}

fn parse_abilities(
    pokerole_data: &PokeroleDataBundle,
    custom_abilities: Vec<CustomAbility>,
) -> (Vec<String>, HashMap<String, Ability>) {
    let mut ability_names = Vec::default();
    let mut ability_hash_map = HashMap::default();
    for x in &pokerole_data.abilities {
        ability_names.push(x.name.clone());
        ability_hash_map.insert(x.name.to_lowercase(), Ability::from_pokerole(x));
    }

    for x in custom_abilities {
        if !ability_names.contains(&x.name) {
            ability_names.push(x.name.clone());
        }

        ability_hash_map.insert(x.name.to_lowercase(), Ability::from_custom_data(x));
    }

    (ability_names, ability_hash_map)
}

fn parse_natures(pokerole_data: &PokeroleDataBundle) -> (Vec<String>, HashMap<String, Nature>) {
    let mut nature_names = Vec::default();
    let mut nature_hash_map = HashMap::default();
    for x in &pokerole_data.natures {
        nature_names.push(x.name.clone());
        nature_hash_map.insert(x.name.to_lowercase(), Nature::from_pokerole(x));
    }
    (nature_names, nature_hash_map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the game data repositories"]
    fn parses_game_data() {
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("missing {name}"));
        let paths = DataPaths {
            pokemon_api: var("POKEMON_API"),
            pokerole_data: var("POKEROLE_DATA").into(),
            custom_data: var("CUSTOM_DATA").into(),
        };
        let data = parse_data(&paths);

        assert!(!data.base_data.pokemon.is_empty());
        assert!(!data.base_data.moves.is_empty());

        // The species ID is what characters store, so a custom one must never be replaced.
        let custom_pokemon = data
            .custom_data
            .values()
            .flat_map(|x| x.pokemon.values())
            .filter(|x| x.is_custom);
        for x in custom_pokemon {
            assert!(x.species_id.0 >= 50000, "{}: {:?}", x.name, x.species_id);
        }
    }

    #[test]
    #[ignore = "needs the game data repositories"]
    fn species_id_is_kept_when_based_on_an_official_pokemon() {
        let api = pokemon_api_parser::parse_pokemon_api(
            std::env::var("POKEMON_API").expect("missing POKEMON_API"),
        );
        let parse = |name: &str, ids: &str| {
            let raw: CustomPokemon = serde_json::from_str(&format!(
                r#"{{"name": "{name}", {ids} "base_hp": 3, "strength": "1/3", "dexterity": "1/3",
                "vitality": "1/3", "special": "1/3", "insight": "1/3", "type1_override": "Bug",
                "ability1_override": "Quark Drive", "height_override_in_meters": 1.0,
                "weight_override_in_kilograms": 1.0, "moves": {{}}}}"#
            ))
            .unwrap();
            Pokemon::from_custom_data(&raw, &api)
        };

        let based_on_api = parse("Velozolt", r#""species_id": 50014, "api_id": 880,"#).unwrap();
        assert_eq!(50014, based_on_api.species_id.0);
        assert!(based_on_api.is_custom);
        assert!(based_on_api.species_data.is_some());

        let similar_name = parse("Iron Hero", r#""species_id": 50011,"#).unwrap();
        assert_eq!(50011, similar_name.species_id.0);
        assert!(similar_name.species_data.is_none());

        let official = parse("Dracozolt", "").unwrap();
        assert_eq!(880, official.species_id.0);
        assert!(!official.is_custom);

        assert!(parse("Velozolt", r#""species_id": 14, "api_id": 880,"#).is_err());
    }
}
