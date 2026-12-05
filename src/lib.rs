//! The code which has not been moved into the `backend` or `discord` crates yet.
//! It never depends on `discord`. See `docs/adr/adr001_decoupling_from_discord.md`.

mod commands;
mod database_mocks;
mod shared;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

// Everything `discord` uses from here. This list should only shrink once code moves out.
pub use commands::get_all_global_commands;
pub use shared::PoiseContext;
pub use shared::cache::{CharacterCacheItem, WalletCacheItem};
pub use shared::constants::{COC_SERVER_ID, DISCORD_MESSAGE_LENGTH_LIMIT, ERROR_LOG_CHANNEL};
pub use shared::data::Data;
pub use shared::utility::message_splitting::{
    split_long_messages, split_long_messages_with_custom_max_length,
};
