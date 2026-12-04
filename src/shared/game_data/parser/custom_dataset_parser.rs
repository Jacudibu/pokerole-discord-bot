use crate::shared::game_data::GameData;
use crate::shared::game_data::ability::Ability;
use crate::shared::game_data::coc_boon::CocBoon;
use crate::shared::game_data::errors::DataParsingError;
use crate::shared::game_data::item::Item;
use crate::shared::game_data::r#move::Move;
use crate::shared::game_data::parser::custom_data::parser::CustomDataBundle;
use crate::shared::game_data::parser::issue_handler::{IssueHandler, IssueStorage};
use crate::shared::game_data::parser::{custom_data, file_reader};
use crate::shared::game_data::pokemon::Pokemon;
use crate::shared::game_data::pokemon_api::pokemon_api_parser::PokemonApiData;
use crate::shared::game_data::potion::Potion;
use crate::shared::game_data::status_effect::StatusEffect;
use crate::shared::game_data::weather::Weather;
use log::info;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Deserialize)]
struct CustomDataSet {
    name: String,
    path: String,
    server_id: i64,
    fallback_id: Option<i64>,
}

pub fn parse(
    base_path: &Path,
    base_data: &GameData,
    pokemon_api_data: &HashMap<String, PokemonApiData>,
) -> HashMap<i64, GameData> {
    let path = base_path.join("custom_server_data");
    let custom_data_sets =
        file_reader::parse_file::<Vec<CustomDataSet>>(path.join("data_mapping.json"))
            .expect("This file should always exist!");

    let mut result = HashMap::default();
    // TODO: Parse in order of fallback_id, allowing datasets to "depend" upon each other
    for x in custom_data_sets {
        info!("Parsing custom data set: {}", x.path);
        let (parsed_data, issues) = custom_data::parser::parse(path.join(x.path).as_path());
        let parsed_data_set = parse_custom(
            base_data,
            x.server_id,
            x.name,
            parsed_data,
            pokemon_api_data,
            issues,
        );
        result.insert(x.server_id, parsed_data_set);
    }

    result
}

pub fn parse_custom(
    base_data: &GameData,
    id: i64,
    name: String,
    custom: CustomDataBundle,
    pokemon_api_data: &HashMap<String, PokemonApiData>,
    mut issues: IssueStorage,
) -> GameData {
    let mut data = base_data.clone();

    data.name = name;
    data.id = id;

    for x in custom.pokemon {
        match Pokemon::from_custom_data(&x, pokemon_api_data) {
            Ok(pokemon) => {
                data.pokemon_by_database_id
                    .insert(pokemon.species_id, pokemon.clone());
                if data
                    .pokemon
                    .insert(x.name.to_lowercase(), pokemon)
                    .is_none()
                {
                    data.pokemon_names.push(x.name)
                };
            }
            Err(e) => issues.handle_issue(format!(
                "Was unable to parse override for {}. Error: {e}",
                x.name
            )),
        }
    }

    add_custom_data(
        custom.abilities,
        &mut data.abilities,
        &mut data.ability_names,
        Ability::from_custom_data,
        |x| x.name.clone(),
    );

    add_custom_data_and_track_issues(
        custom.items,
        &mut data.items,
        &mut data.item_names,
        Item::from_custom_data,
        |x| x.name.clone(),
        &mut issues,
    );

    add_custom_data_and_track_issues(
        custom.moves,
        &mut data.moves,
        &mut data.move_names,
        Move::from_custom_data,
        |x| x.name.clone(),
        &mut issues,
    );

    add_custom_data(
        custom.potions,
        &mut data.potions,
        &mut data.potion_names,
        Potion::from_custom_data,
        |x| x.name.clone(),
    );

    add_custom_data(
        custom.status_effects,
        &mut data.status_effects,
        &mut data.status_effects_names,
        StatusEffect::from_custom_data,
        |x| x.name.clone(),
    );

    add_custom_data(
        custom.weather,
        &mut data.weather,
        &mut data.weather_names,
        Weather::from_custom_data,
        |x| x.name.clone(),
    );

    add_custom_data(
        custom.boons,
        &mut data.coc_boons,
        &mut data.coc_boon_names,
        CocBoon::from_custom_data,
        |x| x.name.clone(),
    );

    data.issues = issues.into_option();
    data
}

fn add_custom_data<TInput, TOutput, FnCreate, FnName>(
    data_to_add: Vec<TInput>,
    collection: &mut HashMap<String, TOutput>,
    item_names: &mut Vec<String>,
    create_fn: FnCreate,
    name_fn: FnName,
) where
    FnCreate: Fn(TInput) -> TOutput,
    FnName: Fn(&TInput) -> String,
{
    for x in data_to_add {
        let name = name_fn(&x);
        if collection
            .insert(name.to_lowercase(), create_fn(x))
            .is_none()
        {
            item_names.push(name)
        };
    }
}

fn add_custom_data_and_track_issues<TInput, TOutput, FnCreate, FnName>(
    data_to_add: Vec<TInput>,
    collection: &mut HashMap<String, TOutput>,
    item_names: &mut Vec<String>,
    create_fn: FnCreate,
    name_fn: FnName,
    issues: &mut IssueStorage,
) where
    FnCreate: Fn(TInput) -> Result<TOutput, DataParsingError>,
    FnName: Fn(&TInput) -> String,
{
    for x in data_to_add {
        let name = name_fn(&x);
        match create_fn(x) {
            Ok(output) => {
                if collection.insert(name.to_lowercase(), output).is_none() {
                    item_names.push(name)
                }
            }
            Err(e) => {
                issues.handle_issue(format!("Was unable to parse override for {name}: {e}",));
            }
        }
    }
}
