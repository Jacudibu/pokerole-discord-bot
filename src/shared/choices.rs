//! Command parameter versions of enums which will be part of the game data crate,
//! so that it does not depend on poise. They move to `discord` along with their last command.

use crate::shared::enums::{Gender, RegularPokemonTypes};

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
