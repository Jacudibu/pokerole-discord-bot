pub mod custom_ability;
pub mod custom_item;
pub mod custom_move;
pub mod custom_pokemon;
pub mod custom_potion;
pub mod custom_status_effect;
pub mod custom_weather;
pub mod parser;
pub mod raw_coc_boon;

/// A unique identifier for Pokémon.
/// For values < 50.000, this usually reflects a [PokemonApiId]
/// For values > 50.000, this usually reflects a fully custom-made Pokémon, unique to a particular server.
#[derive(Debug, serde::Deserialize, Eq, PartialEq, Hash, Copy, Clone)]
pub struct PokemonSpeciesId(pub u16);
