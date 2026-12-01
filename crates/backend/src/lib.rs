//! Game and server logic plus persistence, organised by domain. No serenity or poise.
//! See `docs/adr/adr001_decoupling_from_discord.md` and `adr002_backend_structure.md`.

pub mod character;
pub mod actor;
pub mod errors;
pub mod money;
pub mod rolls;
