use crate::shared::enums::{PokemonType, RegionalVariant};
use crate::shared::game_data::pokemon_api::PokemonApiId;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CustomPokemon {
    /// The Pokedex number of this Pokemon.
    pub number: u16,

    /// The ID this Pokémon has within the PokeAPI.
    /// Usually auto-detectable if the name is the same and no different forms (Alola etc.) exist.
    pub api_id: Option<PokemonApiId>,

    /// The [RegionalVariant] of this Pokémon, eg. Alola or Galar.
    pub variant: Option<RegionalVariant>,

    /// Can be used to specify an evolution path.
    /// Required for mons that only evolve from certain regional variants.
    pub evolves_from_override: Option<PokemonApiId>,

    /// The name of this little critter. This will also be how it's found in the bot later.
    pub name: String,

    /// The base HP at level 1 with no stat point investment.
    pub base_hp: u8,

    /// [PokemonType]s are usually automatically populated via PokeAPI, but you can override them here.
    pub type1_override: Option<PokemonType>,

    /// Custom secondary typing.
    /// [type1_override] must be set as well if this is set. Leave empty if you want a monotype.
    pub type2_override: Option<PokemonType>,

    /// The Strength stat jof this critter, following the format "min/max".
    pub strength: String,

    /// The Dexterity stat of this critter, following the format "min/max".
    pub dexterity: String,

    /// The Vitality stat of this critter, following the format "min/max".
    pub vitality: String,

    /// The Special stat of this critter, following the format "min/max".
    pub special: String,

    /// The Insight stat of this critter, following the format "min/max".
    pub insight: String,

    /// All moves this Pokémon can learn by level.
    pub moves: CustomPokemonMoves,
}

#[derive(Debug, Deserialize)]
pub struct CustomPokemonMoves {
    pub bronze: Option<Vec<String>>,
    pub silver: Option<Vec<String>>,
    pub gold: Option<Vec<String>>,
    pub platinum: Option<Vec<String>>,
    pub diamond: Option<Vec<String>>,
}
