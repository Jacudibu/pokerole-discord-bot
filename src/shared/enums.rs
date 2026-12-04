use std::fmt;
use std::fmt::{Display, Formatter};
use std::iter::Iterator;

use serde::Deserialize;
use strum_macros::{EnumIter, EnumString};

// Used by the game data, so they live there.
pub use crate::shared::game_data::enums::{
    CombatOrSocialStat, HappinessDamageModifier, MoveCategory, MoveType, MysteryDungeonRank,
    PokemonGeneration, PokemonType, RegionalVariant, Stat,
};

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

    #[rustfmt::skip]
    pub fn get_tera_unlocked_column(&self) -> ChangeCharacterStatDatabaseColumn {
        match self {
            RegularPokemonTypes::Normal => ChangeCharacterStatDatabaseColumn::TeraUnlockedNormal,
            RegularPokemonTypes::Fighting => ChangeCharacterStatDatabaseColumn::TeraUnlockedFighting,
            RegularPokemonTypes::Flying => ChangeCharacterStatDatabaseColumn::TeraUnlockedFlying,
            RegularPokemonTypes::Poison => ChangeCharacterStatDatabaseColumn::TeraUnlockedPoison,
            RegularPokemonTypes::Ground => ChangeCharacterStatDatabaseColumn::TeraUnlockedGround,
            RegularPokemonTypes::Rock => ChangeCharacterStatDatabaseColumn::TeraUnlockedRock,
            RegularPokemonTypes::Bug => ChangeCharacterStatDatabaseColumn::TeraUnlockedBug,
            RegularPokemonTypes::Ghost => ChangeCharacterStatDatabaseColumn::TeraUnlockedGhost,
            RegularPokemonTypes::Steel => ChangeCharacterStatDatabaseColumn::TeraUnlockedSteel,
            RegularPokemonTypes::Fire => ChangeCharacterStatDatabaseColumn::TeraUnlockedFire,
            RegularPokemonTypes::Water => ChangeCharacterStatDatabaseColumn::TeraUnlockedWater,
            RegularPokemonTypes::Grass => ChangeCharacterStatDatabaseColumn::TeraUnlockedGrass,
            RegularPokemonTypes::Electric => ChangeCharacterStatDatabaseColumn::TeraUnlockedElectric,
            RegularPokemonTypes::Psychic => ChangeCharacterStatDatabaseColumn::TeraUnlockedPsychic,
            RegularPokemonTypes::Ice => ChangeCharacterStatDatabaseColumn::TeraUnlockedIce,
            RegularPokemonTypes::Dragon => ChangeCharacterStatDatabaseColumn::TeraUnlockedDragon,
            RegularPokemonTypes::Dark => ChangeCharacterStatDatabaseColumn::TeraUnlockedDark,
            RegularPokemonTypes::Fairy => ChangeCharacterStatDatabaseColumn::TeraUnlockedFairy,
        }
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

#[derive(PartialEq, Eq, Copy, Clone)]
pub enum ChangeCharacterStatDatabaseColumn {
    TeraUnlockedNormal,
    TeraUnlockedFighting,
    TeraUnlockedFlying,
    TeraUnlockedPoison,
    TeraUnlockedGround,
    TeraUnlockedRock,
    TeraUnlockedBug,
    TeraUnlockedGhost,
    TeraUnlockedSteel,
    TeraUnlockedFire,
    TeraUnlockedWater,
    TeraUnlockedGrass,
    TeraUnlockedElectric,
    TeraUnlockedPsychic,
    TeraUnlockedIce,
    TeraUnlockedDragon,
    TeraUnlockedDark,
    TeraUnlockedFairy,
}

impl ChangeCharacterStatDatabaseColumn {
    pub fn to_column_name<'a>(self) -> &'a str {
        match self {
            ChangeCharacterStatDatabaseColumn::TeraUnlockedNormal => "tera_unlocked_normal",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedFighting => "tera_unlocked_fighting",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedFlying => "tera_unlocked_flying",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedPoison => "tera_unlocked_poison",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedGround => "tera_unlocked_ground",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedRock => "tera_unlocked_rock",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedBug => "tera_unlocked_bug",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedGhost => "tera_unlocked_ghost",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedSteel => "tera_unlocked_steel",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedFire => "tera_unlocked_fire",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedWater => "tera_unlocked_water",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedGrass => "tera_unlocked_grass",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedElectric => "tera_unlocked_electric",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedPsychic => "tera_unlocked_psychic",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedIce => "tera_unlocked_ice",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedDragon => "tera_unlocked_dragon",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedDark => "tera_unlocked_dark",
            ChangeCharacterStatDatabaseColumn::TeraUnlockedFairy => "tera_unlocked_fairy",
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SocialStat {
    Tough,
    Cool,
    Beauty,
    Clever,
    Cute,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize)]
pub enum Gender {
    Genderless = 0,
    Male = 1,
    Female = 2,
}

impl fmt::Display for Gender {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Gender::Genderless => "–",
            Gender::Male => "M",
            Gender::Female => "F",
        })
    }
}

impl Gender {
    pub fn from_phenotype(value: i64) -> Gender {
        match value {
            1 => Gender::Male,
            2 => Gender::Female,
            _ => Gender::Genderless,
        }
    }
}

#[derive(Debug, Clone, Copy, EnumString)]
pub enum CombatOrSocialStatSimplified {
    Strength,
    Dexterity,
    Vitality,
    Special,
    Insight,
    VitalityOrInsight,
    HP,
    Tough,
    Cool,
    Beauty,
    Clever,
    Cute,
    Will,
    Copied,
    ToughOrCute,
    MissingBeauty,
    Varies,
    Rank,
}
