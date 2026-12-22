use crate::parser::custom_data::PokemonSpeciesId;
use crate::parser::issue_handler::IssueStorage;
use std::collections::HashMap;
use std::sync::Arc;

pub mod ability;
pub mod emoji;
pub mod item;
pub mod r#move;
pub mod nature;
pub mod pokemon;
pub mod potion;
pub mod status_effect;
pub mod weather;

mod pokemon_api;
mod pokerole_data;

pub mod enums;
pub mod errors;

pub mod coc_boon;
pub mod parser;
pub mod pokemon_abilities;
pub mod pokemon_types;
pub mod type_efficiency;
pub mod validation;

pub const BASE_DATA_ID: i64 = 0;

/// Data which is stored and accessible in all command invocations
#[derive(Clone, Default)]
pub struct GameData {
    pub name: String,
    pub id: i64,
    pub abilities: HashMap<String, ability::Ability>,
    pub ability_names: Vec<String>,
    pub potions: HashMap<String, potion::Potion>,
    pub potion_names: Vec<String>,
    pub items: HashMap<String, item::Item>,
    pub item_names: Vec<String>,
    pub moves: HashMap<String, r#move::Move>,
    pub move_names: Vec<String>,
    pub natures: HashMap<String, nature::Nature>,
    pub nature_names: Vec<String>,
    pub pokemon: HashMap<String, pokemon::Pokemon>,
    pub pokemon_by_database_id: HashMap<PokemonSpeciesId, pokemon::Pokemon>,
    pub pokemon_names: Vec<String>,
    pub status_effects: HashMap<String, status_effect::StatusEffect>,
    pub status_effects_names: Vec<String>,
    pub weather: HashMap<String, weather::Weather>,
    pub weather_names: Vec<String>,

    pub coc_boons: HashMap<String, coc_boon::CocBoon>,
    pub coc_boon_names: Vec<String>,

    // This works on the assumption that issues will be resolved ASAP by the respective data maintainers, so it should never take up much space
    pub issues: Option<IssueStorage>,
}

pub struct MultiSourceGameData {
    pub base_data: Arc<GameData>,
    pub custom_data: Arc<HashMap<i64, GameData>>,

    pub type_efficiency: Arc<type_efficiency::TypeEfficiency>,
}
