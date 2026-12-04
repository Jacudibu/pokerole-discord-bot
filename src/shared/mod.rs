use crate::Error;
use crate::shared::data::Data;

pub mod action_log;
pub mod cache;
pub mod character;
pub mod character_stats;
pub mod choices;
pub mod clunky_stuff;
pub mod constants;
pub mod data;
pub mod dice_rolls;
pub mod discord_error_codes;
pub mod emoji;
pub mod enums;
pub mod errors;
pub mod game_data;
pub mod game_data_lookup;
pub mod metronome;
pub mod permissions;
pub mod persistence;
pub mod purchases;
pub mod response_builders;
pub mod retire_character;
pub mod utility;

/// Alias for a [poise::Context] context.
pub type PoiseContext<'a> = poise::Context<'a, Data, Error>;

/// Alias for a [serenity::all::Context].
pub type SerenityContext = serenity::all::Context;
