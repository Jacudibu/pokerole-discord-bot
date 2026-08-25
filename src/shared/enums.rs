use std::fmt;
use std::fmt::{Display, Formatter};
use std::iter::Iterator;
use std::string::ToString;

use poise::ChoiceParameter;
use serde::Deserialize;
use strum_macros::{EnumIter, EnumString, FromRepr};

use crate::shared::emoji;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, EnumString, Hash, EnumIter)]
pub enum PokemonType {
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
    Shadow,
    Stellar,
}

impl Display for PokemonType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PokemonType::Normal => "<:type_normal:1118590014931095662> Normal",
            PokemonType::Fighting => "<:type_fighting:1118590013194649730> Fighting",
            PokemonType::Flying => "<:type_flying:1118590010359283773> Flying",
            PokemonType::Poison => "<:type_poison:1118590008778047529> Poison",
            PokemonType::Ground => "<:type_ground:1118590006081114325> Ground",
            PokemonType::Rock => "<:type_rock:1118590005082861820> Rock",
            PokemonType::Bug => "<:type_bug:1118594892566908959> Bug",
            PokemonType::Ghost => "<:type_ghost:1118594890461368350> Ghost",
            PokemonType::Steel => "<:type_steel:1118594889131765821> Steel",
            PokemonType::Fire => "<:type_fire:1118594887399514145> Fire",
            PokemonType::Water => "<:type_water:1118594885344297062> Water",
            PokemonType::Grass => "<:type_grass:1118594883754664107> Grass",
            PokemonType::Electric => "<:type_electric:1118594871272415243> Electric",
            PokemonType::Psychic => "<:type_psychic:1118594873755435009> Psychic",
            PokemonType::Ice => "<:type_ice:1118594875085041825> Ice",
            PokemonType::Dragon => "<:type_dragon:1118594876444000357> Dragon",
            PokemonType::Dark => "<:type_dark:1118594879195447387> Dark",
            PokemonType::Fairy => "<:type_fairy:1118594881368100894> Fairy",
            PokemonType::Stellar => "<t:type_stellar:1437796094330409030> Stellar",
            PokemonType::Shadow => "Shadow",
        })
    }
}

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

    pub fn get_tera_used_column(&self) -> ChangeCharacterStatDatabaseColumn {
        match self {
            RegularPokemonTypes::Normal => ChangeCharacterStatDatabaseColumn::TeraUsedNormal,
            RegularPokemonTypes::Fighting => ChangeCharacterStatDatabaseColumn::TeraUsedFighting,
            RegularPokemonTypes::Flying => ChangeCharacterStatDatabaseColumn::TeraUsedFlying,
            RegularPokemonTypes::Poison => ChangeCharacterStatDatabaseColumn::TeraUsedPoison,
            RegularPokemonTypes::Ground => ChangeCharacterStatDatabaseColumn::TeraUsedGround,
            RegularPokemonTypes::Rock => ChangeCharacterStatDatabaseColumn::TeraUsedRock,
            RegularPokemonTypes::Bug => ChangeCharacterStatDatabaseColumn::TeraUsedBug,
            RegularPokemonTypes::Ghost => ChangeCharacterStatDatabaseColumn::TeraUsedGhost,
            RegularPokemonTypes::Steel => ChangeCharacterStatDatabaseColumn::TeraUsedSteel,
            RegularPokemonTypes::Fire => ChangeCharacterStatDatabaseColumn::TeraUsedFire,
            RegularPokemonTypes::Water => ChangeCharacterStatDatabaseColumn::TeraUsedWater,
            RegularPokemonTypes::Grass => ChangeCharacterStatDatabaseColumn::TeraUsedGrass,
            RegularPokemonTypes::Electric => ChangeCharacterStatDatabaseColumn::TeraUsedElectric,
            RegularPokemonTypes::Psychic => ChangeCharacterStatDatabaseColumn::TeraUsedPsychic,
            RegularPokemonTypes::Ice => ChangeCharacterStatDatabaseColumn::TeraUsedIce,
            RegularPokemonTypes::Dragon => ChangeCharacterStatDatabaseColumn::TeraUsedDragon,
            RegularPokemonTypes::Dark => ChangeCharacterStatDatabaseColumn::TeraUsedDark,
            RegularPokemonTypes::Fairy => ChangeCharacterStatDatabaseColumn::TeraUsedFairy,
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
    Experience,
    Money,
    BattlePoints,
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
    TeraUsedNormal,
    TeraUsedFighting,
    TeraUsedFlying,
    TeraUsedPoison,
    TeraUsedGround,
    TeraUsedRock,
    TeraUsedBug,
    TeraUsedGhost,
    TeraUsedSteel,
    TeraUsedFire,
    TeraUsedWater,
    TeraUsedGrass,
    TeraUsedElectric,
    TeraUsedPsychic,
    TeraUsedIce,
    TeraUsedDragon,
    TeraUsedDark,
    TeraUsedFairy,
}

impl ChangeCharacterStatDatabaseColumn {
    pub fn to_column_name<'a>(self) -> &'a str {
        match self {
            ChangeCharacterStatDatabaseColumn::Experience => "experience",
            ChangeCharacterStatDatabaseColumn::Money => "money",
            ChangeCharacterStatDatabaseColumn::BattlePoints => "battle_points",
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
            ChangeCharacterStatDatabaseColumn::TeraUsedNormal => "tera_used_normal",
            ChangeCharacterStatDatabaseColumn::TeraUsedFighting => "tera_used_fighting",
            ChangeCharacterStatDatabaseColumn::TeraUsedFlying => "tera_used_flying",
            ChangeCharacterStatDatabaseColumn::TeraUsedPoison => "tera_used_poison",
            ChangeCharacterStatDatabaseColumn::TeraUsedGround => "tera_used_ground",
            ChangeCharacterStatDatabaseColumn::TeraUsedRock => "tera_used_rock",
            ChangeCharacterStatDatabaseColumn::TeraUsedBug => "tera_used_bug",
            ChangeCharacterStatDatabaseColumn::TeraUsedGhost => "tera_used_ghost",
            ChangeCharacterStatDatabaseColumn::TeraUsedSteel => "tera_used_steel",
            ChangeCharacterStatDatabaseColumn::TeraUsedFire => "tera_used_fire",
            ChangeCharacterStatDatabaseColumn::TeraUsedWater => "tera_used_water",
            ChangeCharacterStatDatabaseColumn::TeraUsedGrass => "tera_used_grass",
            ChangeCharacterStatDatabaseColumn::TeraUsedElectric => "tera_used_electric",
            ChangeCharacterStatDatabaseColumn::TeraUsedPsychic => "tera_used_psychic",
            ChangeCharacterStatDatabaseColumn::TeraUsedIce => "tera_used_ice",
            ChangeCharacterStatDatabaseColumn::TeraUsedDragon => "tera_used_dragon",
            ChangeCharacterStatDatabaseColumn::TeraUsedDark => "tera_used_dark",
            ChangeCharacterStatDatabaseColumn::TeraUsedFairy => "tera_used_fairy",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, poise::ChoiceParameter)]
pub enum MoveType {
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
    Stellar,
    Any,
    #[serde(alias = "Typeless")] // pokerole data
    None,
}

impl fmt::Display for MoveType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MoveType::Normal => "<:type_normal:1118590014931095662> Normal",
            MoveType::Fighting => "<:type_fighting:1118590013194649730> Fighting",
            MoveType::Flying => "<:type_flying:1118590010359283773> Flying",
            MoveType::Poison => "<:type_poison:1118590008778047529> Poison",
            MoveType::Ground => "<:type_ground:1118590006081114325> Ground",
            MoveType::Rock => "<:type_rock:1118590005082861820> Rock",
            MoveType::Bug => "<:type_bug:1118594892566908959> Bug",
            MoveType::Ghost => "<:type_ghost:1118594890461368350> Ghost",
            MoveType::Steel => "<:type_steel:1118594889131765821> Steel",
            MoveType::Fire => "<:type_fire:1118594887399514145> Fire",
            MoveType::Water => "<:type_water:1118594885344297062> Water",
            MoveType::Grass => "<:type_grass:1118594883754664107> Grass",
            MoveType::Electric => "<:type_electric:1118594871272415243> Electric",
            MoveType::Psychic => "<:type_psychic:1118594873755435009> Psychic",
            MoveType::Ice => "<:type_ice:1118594875085041825> Ice",
            MoveType::Dragon => "<:type_dragon:1118594876444000357> Dragon",
            MoveType::Dark => "<:type_dark:1118594879195447387> Dark",
            MoveType::Fairy => "<:type_fairy:1118594881368100894> Fairy",
            MoveType::Stellar => "<t:type_stellar:1437796094330409030> Stellar",
            MoveType::Any => "Any",
            MoveType::None => "Typeless",
        })
    }
}

impl MoveType {
    pub fn has_stab(&self, poke_type: &Option<PokemonType>) -> bool {
        if let Some(poke_type) = poke_type {
            match poke_type {
                PokemonType::Normal => self == &MoveType::Normal,
                PokemonType::Fighting => self == &MoveType::Fighting,
                PokemonType::Flying => self == &MoveType::Flying,
                PokemonType::Poison => self == &MoveType::Poison,
                PokemonType::Ground => self == &MoveType::Ground,
                PokemonType::Rock => self == &MoveType::Rock,
                PokemonType::Bug => self == &MoveType::Bug,
                PokemonType::Ghost => self == &MoveType::Ghost,
                PokemonType::Steel => self == &MoveType::Steel,
                PokemonType::Fire => self == &MoveType::Fire,
                PokemonType::Water => self == &MoveType::Water,
                PokemonType::Grass => self == &MoveType::Grass,
                PokemonType::Electric => self == &MoveType::Electric,
                PokemonType::Psychic => self == &MoveType::Psychic,
                PokemonType::Ice => self == &MoveType::Ice,
                PokemonType::Dragon => self == &MoveType::Dragon,
                PokemonType::Dark => self == &MoveType::Dark,
                PokemonType::Fairy => self == &MoveType::Fairy,
                PokemonType::Stellar => self == &MoveType::Stellar,
                PokemonType::Shadow => false,
            }
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, poise::ChoiceParameter)]
pub enum MoveCategory {
    Physical,
    Special,
    #[serde(alias = "Special/Physical")]
    #[serde(alias = "Physical/Special")]
    #[serde(alias = "Physical/special")] // necessary for Pokerole struggle.
    PhysicalOrSpecial,
    Support,
}

impl fmt::Display for MoveCategory {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MoveCategory::Physical => "<:move_physical:1118637143267487925> Physical",
            MoveCategory::Special => "<:move_special:1118637141862404217> Special",
            MoveCategory::PhysicalOrSpecial => "<:move_physical:1118637143267487925> Physical / <:move_special:1118637141862404217> Special",
            MoveCategory::Support => "<:move_status:1118637139589091338> Support"
        })
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, PartialOrd, Deserialize)]
pub enum MysteryDungeonRank {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
}

impl Display for MysteryDungeonRank {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            MysteryDungeonRank::Bronze => write!(f, "{} Bronze Rank", emoji::RANK_BRONZE),
            MysteryDungeonRank::Silver => write!(f, "{} Silver Rank", emoji::RANK_SILVER),
            MysteryDungeonRank::Gold => write!(f, "{} Gold Rank", emoji::RANK_GOLD),
            MysteryDungeonRank::Platinum => write!(f, "{} Platinum Rank", emoji::RANK_PLATINUM),
            MysteryDungeonRank::Diamond => write!(f, "{} Diamond Rank", emoji::RANK_DIAMOND),
        }
    }
}

impl MysteryDungeonRank {
    pub fn name_without_emoji(&self) -> &str {
        match self {
            MysteryDungeonRank::Bronze => "Bronze Rank",
            MysteryDungeonRank::Silver => "Silver Rank",
            MysteryDungeonRank::Gold => "Gold Rank",
            MysteryDungeonRank::Platinum => "Platinum Rank",
            MysteryDungeonRank::Diamond => "Diamond Rank",
        }
    }

    pub fn die_count(&self) -> u8 {
        match self {
            MysteryDungeonRank::Bronze => 1,
            MysteryDungeonRank::Silver => 2,
            MysteryDungeonRank::Gold => 3,
            MysteryDungeonRank::Platinum => 4,
            MysteryDungeonRank::Diamond => 5,
        }
    }

    pub fn from_level(level: u8) -> Self {
        match level {
            1 => MysteryDungeonRank::Bronze,
            2..=3 => MysteryDungeonRank::Silver,
            4..=7 => MysteryDungeonRank::Gold,
            8..=15 => MysteryDungeonRank::Platinum,
            _ => MysteryDungeonRank::Diamond,
        }
    }

    pub fn emoji_string(&self) -> &str {
        match self {
            MysteryDungeonRank::Bronze => emoji::RANK_BRONZE,
            MysteryDungeonRank::Silver => emoji::RANK_SILVER,
            MysteryDungeonRank::Gold => emoji::RANK_GOLD,
            MysteryDungeonRank::Platinum => emoji::RANK_PLATINUM,
            MysteryDungeonRank::Diamond => emoji::RANK_DIAMOND,
        }
    }

    pub fn social_stat_points(&self) -> u8 {
        match self {
            MysteryDungeonRank::Bronze => 4,
            MysteryDungeonRank::Silver => 4 + 2,
            MysteryDungeonRank::Gold => 4 + 4,
            MysteryDungeonRank::Platinum => 4 + 6,
            MysteryDungeonRank::Diamond => 4 + 8,
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize)]
pub enum RegionalVariant {
    Alola,
    Galar,
    Hisui,
    Paldea,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize, EnumString, poise::ChoiceParameter)]
pub enum Stat {
    Strength,
    Dexterity,
    Vitality,
    Special,
    Insight,
    /// Used for Struggle
    StrengthOrSpecial,
    /// Used for Copycat
    Copy,
    /// Used for Fixed Damage moves
    Rank,
    // Used for Return
    StrengthPlusRank,
    // Used for Frustration
    StrengthMinusRank,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SocialStat {
    Tough,
    Cool,
    Beauty,
    Clever,
    Cute,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize, ChoiceParameter)]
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

impl fmt::Display for Stat {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stat::Strength => "Strength",
            Stat::Dexterity => "Dexterity",
            Stat::Vitality => "Vitality",
            Stat::Special => "Special",
            Stat::Insight => "Insight",
            Stat::StrengthOrSpecial => "Strength / Special",
            Stat::Copy => "Copy",
            Stat::Rank => "Rank",
            Stat::StrengthPlusRank => "Strength + Rank",
            Stat::StrengthMinusRank => "Strength - Rank",
        })
    }
}

#[derive(Debug, Clone, Copy, EnumString, poise::ChoiceParameter)]
pub enum CombatOrSocialStat {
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
    Brawl,
    Channel,
    Clash,
    Evasion,
    Alert,
    Athletic,
    Nature,
    Stealth,
    Allure,
    Etiquette,
    Intimidate,
    Perform,
    Will,
    Copied,
    ToughOrCute,
    MissingBeauty,
    BrawlOrChannel,
    Varies,
    Medicine,
    Empathy,
    Rank,
}

#[derive(Debug, Clone, Copy, EnumString, poise::ChoiceParameter)]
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

impl fmt::Display for CombatOrSocialStat {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CombatOrSocialStat::Strength => "Strength",
            CombatOrSocialStat::Dexterity => "Dexterity",
            CombatOrSocialStat::Vitality => "Vitality",
            CombatOrSocialStat::Special => "Special",
            CombatOrSocialStat::Insight => "Insight",
            CombatOrSocialStat::VitalityOrInsight => "Vitality / Insight",
            CombatOrSocialStat::HP => "HP",
            CombatOrSocialStat::Tough => "Tough",
            CombatOrSocialStat::Cool => "Cool",
            CombatOrSocialStat::Beauty => "Beauty",
            CombatOrSocialStat::Clever => "Clever",
            CombatOrSocialStat::Cute => "Cute",
            CombatOrSocialStat::Brawl => "Brawl",
            CombatOrSocialStat::Channel => "Channel",
            CombatOrSocialStat::Clash => "Clash",
            CombatOrSocialStat::Evasion => "Evasion",
            CombatOrSocialStat::Alert => "Alert",
            CombatOrSocialStat::Athletic => "Athletic",
            CombatOrSocialStat::Nature => "Nature",
            CombatOrSocialStat::Stealth => "Stealth",
            CombatOrSocialStat::Allure => "Allure",
            CombatOrSocialStat::Etiquette => "Etiquette",
            CombatOrSocialStat::Intimidate => "Intimidate",
            CombatOrSocialStat::Perform => "Perform",
            CombatOrSocialStat::Will => "Will",
            CombatOrSocialStat::Copied => "Copied",
            CombatOrSocialStat::ToughOrCute => "Tough / Cute",
            CombatOrSocialStat::MissingBeauty => "5 - Beauty",
            CombatOrSocialStat::BrawlOrChannel => "Brawl / Channel",
            CombatOrSocialStat::Varies => "Varies",
            CombatOrSocialStat::Medicine => "Medicine",
            CombatOrSocialStat::Empathy => "Empathy",
            CombatOrSocialStat::Rank => "Rank",
        })
    }
}

#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum HappinessDamageModifier {
    Happiness,
    MissingHappiness,
}

impl fmt::Display for HappinessDamageModifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HappinessDamageModifier::Happiness => "Happiness",
            HappinessDamageModifier::MissingHappiness => "Missing Happiness",
        })
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialOrd, PartialEq)]
pub enum PokemonGeneration {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
}

impl PokemonGeneration {
    pub fn has_animated_sprite(&self) -> bool {
        self <= &PokemonGeneration::Five
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    Deserialize,
    PartialOrd,
    PartialEq,
    poise::ChoiceParameter,
    sqlx::Type,
    FromRepr,
)]
#[repr(i64)]
pub enum QuestParticipantSelectionMechanism {
    #[name = "First Come First Serve"]
    FirstComeFirstServe = 1,
    #[name = "GM Picks"]
    GMPicks = 2,
    Random = 3,
}
