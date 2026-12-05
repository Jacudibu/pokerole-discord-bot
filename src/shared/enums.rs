use std::fmt;
use std::fmt::{Display, Formatter};
use std::iter::Iterator;

use serde::Deserialize;
use strum_macros::{EnumIter, EnumString};

// Used by the game data, so they live there.
pub use game_data::enums::{Gender, MysteryDungeonRank, PokemonType, RegionalVariant};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, EnumString, Hash, EnumIter)]
#[strum(ascii_case_insensitive)]
pub enum RegularPokemonTypes {
    Normal,
    Fighting,
    Flying,
    Poison,
    Ground,
    Rock,
    Bug,
    Ghost,
    Steel,
    Fire,
    Water,
    Grass,
    Electric,
    Psychic,
    Ice,
    Dragon,
    Dark,
    Fairy,
}

impl RegularPokemonTypes {
    pub fn get_names_vec() -> Vec<String> {
        vec![
            String::from("Normal"),
            String::from("Fighting"),
            String::from("Flying"),
            String::from("Poison"),
            String::from("Ground"),
            String::from("Rock"),
            String::from("Bug"),
            String::from("Ghost"),
            String::from("Steel"),
            String::from("Fire"),
            String::from("Water"),
            String::from("Grass"),
            String::from("Electric"),
            String::from("Psychic"),
            String::from("Ice"),
            String::from("Dragon"),
            String::from("Dark"),
            String::from("Fairy"),
        ]
    }
}

impl Display for RegularPokemonTypes {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RegularPokemonTypes::Normal => "<:type_normal:1118590014931095662> Normal",
            RegularPokemonTypes::Fighting => "<:type_fighting:1118590013194649730> Fighting",
            RegularPokemonTypes::Flying => "<:type_flying:1118590010359283773> Flying",
            RegularPokemonTypes::Poison => "<:type_poison:1118590008778047529> Poison",
            RegularPokemonTypes::Ground => "<:type_ground:1118590006081114325> Ground",
            RegularPokemonTypes::Rock => "<:type_rock:1118590005082861820> Rock",
            RegularPokemonTypes::Bug => "<:type_bug:1118594892566908959> Bug",
            RegularPokemonTypes::Ghost => "<:type_ghost:1118594890461368350> Ghost",
            RegularPokemonTypes::Steel => "<:type_steel:1118594889131765821> Steel",
            RegularPokemonTypes::Fire => "<:type_fire:1118594887399514145> Fire",
            RegularPokemonTypes::Water => "<:type_water:1118594885344297062> Water",
            RegularPokemonTypes::Grass => "<:type_grass:1118594883754664107> Grass",
            RegularPokemonTypes::Electric => "<:type_electric:1118594871272415243> Electric",
            RegularPokemonTypes::Psychic => "<:type_psychic:1118594873755435009> Psychic",
            RegularPokemonTypes::Ice => "<:type_ice:1118594875085041825> Ice",
            RegularPokemonTypes::Dragon => "<:type_dragon:1118594876444000357> Dragon",
            RegularPokemonTypes::Dark => "<:type_dark:1118594879195447387> Dark",
            RegularPokemonTypes::Fairy => "<:type_fairy:1118594881368100894> Fairy",
        })
    }
}
