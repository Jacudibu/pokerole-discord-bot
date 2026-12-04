use crate::shared::game_data::enums::{PokemonType, RegionalVariant};
use crate::shared::game_data::parser::custom_data::PokemonSpeciesId;
use crate::shared::game_data::pokemon_api::PokemonApiId;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CustomPokemon {
    /// The Pokédex number of this Pokémon.
    /// Can be left empty for fully custom Pokémon. There is no logic bound to it besides displaying it in stat sheets.
    pub number: Option<u16>,

    /// The ID this Pokémon has within the PokeAPI.
    /// Usually auto-detectable if the name is the same and no different forms (Alola etc.) exist.
    /// Can be left empty if you are creating a fully custom Pokémon that should not be based on something else.
    pub api_id: Option<PokemonApiId>,

    /// Each character currently stores the [api_id] assigned to the Pokémon it represents in the database.
    /// Now, what if we want a custom Pokémon? We'll need to define our own species ID.
    /// # !!! This is a footgun !!!
    /// - Only set this if you want to create a fully custom Pokémon. Otherwise, it will already default to the [api_id].
    /// - You must also set [api_id] to base it off of an existing Pokémon for TMs and Egg moves.
    ///   You can override everything else yourself, but this is a mandatory step in the parsing process.
    /// - In order to avoid conflicts, the value should be somewhere in between 50.000 and 60.000.
    ///   PokeAPI currently goes up to 13.000. Should last us another 20 years before we run into a problem.
    ///   The bot will refuse to parse values below 50k, the underlying u16::MAX value is 65.535.
    /// - It needs to be unique per server.
    ///   The parser will throw an error if there are conflicts...
    ///   However, one of the conflicting mons will always end up in the bot.
    ///   At that point weird things are already bound to happen to affected characters if it is the wrong one.
    /// - Once a character has been created for this custom Pokémon, this value should never change again.
    pub species_id: Option<PokemonSpeciesId>,

    /// The [RegionalVariant] of this Pokémon, eg. Alola or Galar.
    pub variant: Option<RegionalVariant>,

    /// Can be used to specify an evolution path.
    /// Required for mons that only evolve from certain regional variants or for custom creations.
    /// **If you are creating a fully custom Pokémon and want it to evolve from something, this must be set!**
    /// You may refer the [species_id] of another custom Pokémon here.
    pub evolves_from_override: Option<PokemonSpeciesId>,

    /// The name of this little critter. This will also be how it's found in the bot later.
    pub name: String,

    /// By default, the official Weight is polled through PokeAPI, but you can override it here.
    pub weight_override_in_kilograms: Option<f32>,

    /// By default, the official Height is polled through PokeAPI, but you can override it here.
    pub height_override_in_meters: Option<f32>,

    /// The base HP at level 1 with no stat point investment.
    pub base_hp: u8,

    /// [PokemonType]s are usually automatically populated via PokeAPI, but you can override them here.
    pub type1_override: Option<PokemonType>,

    /// Custom secondary typing.
    /// [type1_override] must be set as well if this is set. Leave empty if you want a monotype.
    pub type2_override: Option<PokemonType>,

    /// Override the ability of this Pokémon.
    /// Note that setting this will unset *all* default abilities on it.
    /// You will need to set [ability2_override] and [ability_hidden_override] as well to have them show up.
    pub ability1_override: Option<String>,

    /// Override the second ability of this Pokémon.
    /// Only use together with [ability1_override]. You need to set all of them manually.
    pub ability2_override: Option<String>,

    /// Override the hidden ability of this Pokémon.
    /// Only use together with [ability1_override]. You need to set all of them manually.
    pub ability_hidden_override: Option<String>,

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
    /// Moves that should be available at PMD's bronze rank.
    pub bronze: Option<Vec<String>>,

    /// Moves that should be available at PMD's silver rank.
    pub silver: Option<Vec<String>>,

    /// Moves that should be available at PMD's gold rank.
    pub gold: Option<Vec<String>>,

    /// Moves that should be available at PMD's platinum rank.
    pub platinum: Option<Vec<String>>,

    /// Moves that should be available at PMD's diamond rank.
    pub diamond: Option<Vec<String>>,

    /// Moves that should be available via TMs. Usually those are autopopulated via PokeApi.
    pub tm: Option<Vec<String>>,

    /// Moves that should be available via Tutor. Usually those are autopopulated via PokeApi.
    pub tutor: Option<Vec<String>>,

    /// Moves that should be available via Eggs. Usually those are autopopulated via PokeApi.
    pub egg: Option<Vec<String>>,
}
