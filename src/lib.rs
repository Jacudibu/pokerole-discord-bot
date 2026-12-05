//! The code which has not been moved into the `backend` or `discord` crates yet.
//! It never depends on `discord`. See `docs/adr/adr001_decoupling_from_discord.md`.

mod commands;
mod database_mocks;
mod shared;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

// Everything `discord` uses from here. This list should only shrink once code moves out.
// GameData, GenericCharacterStats and stats_form_of_species are only here for the stat editor until the game data and character sheet move.
pub use commands::autocompletion::{
    autocomplete_ability, autocomplete_character_name, autocomplete_coc_boon,
    autocomplete_currency_name, autocomplete_dataset_name, autocomplete_item, autocomplete_move,
    autocomplete_nature, autocomplete_owned_character_name, autocomplete_pokemon,
    autocomplete_pokemon_type, autocomplete_potion, autocomplete_retired_character_name,
    autocomplete_rule, autocomplete_server_name, autocomplete_status_effect,
    autocomplete_wallet_name, autocomplete_weather,
};
pub use commands::pokemon_from_autocomplete_string;
pub use commands::{
    announce_level_up, ensure_user_exists, parse_character_names, parse_variadic_args, send_error,
};
pub use commands::{
    ensure_guild_exists, find_character, find_wallet, get_all_global_commands, is_user_admin_or_gm,
};
pub use game_data::GameData;
pub use game_data::parser::custom_data::PokemonSpeciesId;
pub use game_data::parser::multi_source_parser::{DataPaths, parse_data};
pub use game_data::weather::Weather;
pub use shared::PoiseContext;
pub use shared::action_log::{ActionType, LogActionArguments, log_action};
pub use shared::character::{
    update_character_post_with_game_data, update_character_post_with_poise_context,
    update_character_post_with_serenity_context,
};
pub use shared::character_stats::GenericCharacterStats;
pub use shared::choices::GenderChoice;
pub use shared::choices::PokemonTypeChoice;
pub use shared::constants::{COC_SERVER_ID, DISCORD_MESSAGE_LENGTH_LIMIT, ERROR_LOG_CHANNEL};
pub use shared::data::Data;
pub use shared::dice_rolls::render_roll;
pub use shared::emoji::{get_any_pokemon_emoji_with_space, get_character_emoji};
pub use shared::enums::RegularPokemonTypes;
pub use shared::game_data_lookup::GameDataLookup;
pub use shared::persistence::{get_user_active_data_source_id, get_user_data_sources};
pub use shared::utility::button_building::create_button;
pub use shared::utility::error_handling::handle_error_during_message_edit;
pub use shared::utility::error_handling::log_error;
pub use shared::utility::input_validation::validate_user_input;
pub use shared::utility::level_calculations::stats_form_of_species;
pub use shared::utility::message_splitting::{
    split_long_messages, split_long_messages_with_custom_max_length,
};

pub use shared::emoji_creation::create_emojis_for_pokemon;
