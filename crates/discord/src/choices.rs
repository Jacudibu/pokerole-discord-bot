//! Command parameter versions of enums from crates which don't depend on poise.

use crate::pokemon_types::RegularPokemonTypes;
use backend::character::limit_breaks::LimitBreakRule;
use backend::character::slots::SlotFormula;
use game_data::enums::Gender;

/// Command parameter for [SlotFormula].
#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum SlotFormulaChoice {
    #[name = "1 slot, +1 every 5 total levels (default)"]
    EveryFiveLevels,
    #[name = "2 slots, +1 at total level 5 and 10, then +1 every 10 levels"]
    TwoThenEveryTenLevels,
}

impl From<SlotFormulaChoice> for SlotFormula {
    fn from(value: SlotFormulaChoice) -> Self {
        match value {
            SlotFormulaChoice::EveryFiveLevels => SlotFormula::EveryFiveLevels,
            SlotFormulaChoice::TwoThenEveryTenLevels => SlotFormula::TwoThenEveryTenLevels,
        }
    }
}

/// Command parameter for [LimitBreakRule].
#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum LimitBreakRuleChoice {
    #[name = "Every limit break raises the cost for all stats (default)"]
    SharedBetweenStats,
    #[name = "Every limit break only raises the cost for the same stat"]
    PerStat,
}

impl From<LimitBreakRuleChoice> for LimitBreakRule {
    fn from(value: LimitBreakRuleChoice) -> Self {
        match value {
            LimitBreakRuleChoice::SharedBetweenStats => LimitBreakRule::SharedBetweenStats,
            LimitBreakRuleChoice::PerStat => LimitBreakRule::PerStat,
        }
    }
}

/// Command parameter for [Gender].
#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum GenderChoice {
    Genderless,
    Male,
    Female,
}

impl From<GenderChoice> for Gender {
    fn from(value: GenderChoice) -> Self {
        match value {
            GenderChoice::Genderless => Gender::Genderless,
            GenderChoice::Male => Gender::Male,
            GenderChoice::Female => Gender::Female,
        }
    }
}

/// Command parameter for [RegularPokemonTypes].
#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum PokemonTypeChoice {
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

impl From<PokemonTypeChoice> for RegularPokemonTypes {
    fn from(value: PokemonTypeChoice) -> Self {
        match value {
            PokemonTypeChoice::Normal => RegularPokemonTypes::Normal,
            PokemonTypeChoice::Fighting => RegularPokemonTypes::Fighting,
            PokemonTypeChoice::Flying => RegularPokemonTypes::Flying,
            PokemonTypeChoice::Poison => RegularPokemonTypes::Poison,
            PokemonTypeChoice::Ground => RegularPokemonTypes::Ground,
            PokemonTypeChoice::Rock => RegularPokemonTypes::Rock,
            PokemonTypeChoice::Bug => RegularPokemonTypes::Bug,
            PokemonTypeChoice::Ghost => RegularPokemonTypes::Ghost,
            PokemonTypeChoice::Steel => RegularPokemonTypes::Steel,
            PokemonTypeChoice::Fire => RegularPokemonTypes::Fire,
            PokemonTypeChoice::Water => RegularPokemonTypes::Water,
            PokemonTypeChoice::Grass => RegularPokemonTypes::Grass,
            PokemonTypeChoice::Electric => RegularPokemonTypes::Electric,
            PokemonTypeChoice::Psychic => RegularPokemonTypes::Psychic,
            PokemonTypeChoice::Ice => RegularPokemonTypes::Ice,
            PokemonTypeChoice::Dragon => RegularPokemonTypes::Dragon,
            PokemonTypeChoice::Dark => RegularPokemonTypes::Dark,
            PokemonTypeChoice::Fairy => RegularPokemonTypes::Fairy,
        }
    }
}
