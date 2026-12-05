use crate::Error;
use crate::shared::data::Data;

pub mod cache;
pub mod constants;
pub mod data;
pub mod enums;
pub mod errors;
pub mod game_data_lookup;
pub mod persistence;
pub mod utility;

/// Alias for a [poise::Context] context.
pub type PoiseContext<'a> = poise::Context<'a, Data, Error>;

/// Alias for a [serenity::all::Context].
pub type SerenityContext = serenity::all::Context;
