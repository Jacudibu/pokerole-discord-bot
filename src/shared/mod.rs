use crate::Error;
use crate::shared::data::Data;

pub mod cache;
pub mod constants;
pub mod data;
pub mod errors;
pub mod utility;

/// Alias for a [poise::Context] context.
pub type PoiseContext<'a> = poise::Context<'a, Data, Error>;
