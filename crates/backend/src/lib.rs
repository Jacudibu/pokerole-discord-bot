//! Game and server logic plus persistence, organised by domain. No serenity or poise.
//! See `docs/adr/adr001_decoupling_from_discord.md` and `adr002_backend_structure.md`.

pub mod actor;
pub mod backup;
pub mod character;
pub mod data_source;
pub mod emoji;
pub mod encounter;
pub mod errors;
pub mod guild;
pub mod money;
pub mod quest;
pub mod rolls;
pub mod schedule;
pub mod time_offset;
