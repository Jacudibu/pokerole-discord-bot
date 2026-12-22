use crate::emoji;
use crate::enums::poke_role_rank::PokeRoleRank;
use crate::enums::{MysteryDungeonRank, PokemonGeneration, RegionalVariant, Stat};
use crate::errors::DataParsingError;
use crate::parser::custom_data::PokemonSpeciesId;
use crate::parser::custom_data::custom_pokemon::{CustomPokemon, CustomPokemonMoves};
use crate::pokemon_abilities::PokemonAbilities;
use crate::pokemon_api::PokemonApiId;
use crate::pokemon_api::pokemon_api_parser::{PokedexEntry, PokemonApiData};
use crate::pokemon_types::PokemonTypes;
use crate::pokerole_data::raw_pokemon::{RawPokemonMoveLearnedByLevelUp, RawPokerolePokemon};
use log::warn;
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::fmt::Formatter;
use std::str::FromStr;

#[derive(Debug, Clone)]
pub struct PokemonSpeciesData {
    pub has_gender_differences: bool,
    pub generation: PokemonGeneration,
    pub pokedex_entries: Vec<PokedexEntry>,
}

impl PokemonSpeciesData {
    pub fn from(api: &PokemonApiData) -> Self {
        PokemonSpeciesData {
            generation: api.generation,
            has_gender_differences: api.has_gender_differences,
            pokedex_entries: api.pokedex_entries.clone(),
        }
    }
}

#[derive(Eq, PartialEq, Debug, Copy, Clone)]
pub enum DataSource {
    Custom,
    PokeRole,
}

#[derive(Debug, Clone)]
pub struct Pokemon {
    pub number: Option<u16>,
    /// For regular Pokémon, this is just the [poke_api_id].
    /// Custom Pokémon should have a custom database_id defined in their dataset.
    pub species_id: PokemonSpeciesId,
    pub is_custom: bool,
    pub data_source: DataSource,
    pub species_data: Option<PokemonSpeciesData>,
    pub regional_variant: Option<RegionalVariant>,
    pub evolves_from: Option<PokemonSpeciesId>,
    pub api_issue: Option<ApiIssueType>,
    pub name: String,
    pub types: PokemonTypes,
    pub base_hp: u8,
    pub strength: PokemonStat,
    pub dexterity: PokemonStat,
    pub vitality: PokemonStat,
    pub special: PokemonStat,
    pub insight: PokemonStat,
    pub abilities: PokemonAbilities,
    pub height: Height,
    pub weight: Weight,
    pub moves: LearnablePokemonMoves,
}

impl Pokemon {
    fn header_string(&self, emoji: String) -> String {
        let number = self.number;
        format!(
            "### {}{} [#{}]\n",
            emoji,
            self.name,
            if let Some(number) = number {
                number.to_string()
            } else {
                "???".into()
            }
        )
    }

    pub fn add_pre_evo_moves(&mut self, pre_evo_learns: &LearnablePokemonMoves) {
        let mut was_pre_evo_move_added = false;
        for x in &pre_evo_learns.by_pokerole_rank {
            if self.moves.by_pokerole_rank.iter().all(|f| f.name != x.name) {
                let name = if x.name.contains('¹') {
                    x.name.replace('¹', "²")
                } else {
                    x.name.to_owned() + "¹"
                };

                self.moves
                    .by_pokerole_rank
                    .push(PokemonMoveLearnedByRank { name, rank: x.rank });
                was_pre_evo_move_added = true;
            }
        }

        for x in &pre_evo_learns.by_egg {
            self.moves.by_egg.push(x.clone());
        }

        if was_pre_evo_move_added {
            self.moves
                .by_pokerole_rank
                .sort_by(|a, b| a.name.cmp(&b.name));
        }
    }

    pub fn has_animated_sprite(&self) -> bool {
        let Some(species_data) = &self.species_data else {
            return false;
        };

        species_data.generation.has_animated_sprite()
            && self.regional_variant.is_none()
            && self.number != Some(561) // 561 => Sigilyph animated sprite is broken
    }

    pub fn build_pokedex_string(&self) -> String {
        let mut result = std::format!("## {} Pokedex Entries\n", self.name);
        let Some(species_data) = &self.species_data else {
            result.push_str("**Unknown Species!**");
            return result;
        };

        for x in &species_data.pokedex_entries {
            result.push_str("**");
            result.push_str(&x.version);
            result.push_str("**: ");
            result.push_str(&x.text);
            result.push('\n');
        }
        result
    }

    pub fn get_stat(&self, stat: &Stat) -> &PokemonStat {
        match stat {
            Stat::Strength => &self.strength,
            Stat::Dexterity => &self.dexterity,
            Stat::Vitality => &self.vitality,
            Stat::Special => &self.special,
            Stat::Insight => &self.insight,
            _ => panic!("Unexpected stat: {}", stat),
        }
    }

    pub fn build_all_learnable_moves_list(&self, emoji: String) -> impl Into<String> {
        let mut result = self.header_string(emoji);

        if let Some(issue) = self.api_issue {
            if issue == ApiIssueType::FoundNothing {
                result.push_str("\nUnable to match any species to this particular Pokémon when searching for TM Moves. Only custom data is shown.");
            } else if issue == ApiIssueType::IsLegendary {
                result.push_str(
                    "\nToo lazy to be bothered to get this to work for legendary Pokémon, sorry! Only custom data is shown.",
                );
            } else {
                result.push_str("\n**Struggling to match an exact species to this particular Pokémon when searching for TM Moves. Take the values here with a grain of salt!**\n");
            }
        }

        self.append_all_learnable_moves(&mut result);

        result
    }

    fn append_all_learnable_moves(&self, result: &mut String) {
        Pokemon::append_moves(result, ":cd:", "TM Moves", self.moves.by_machine.clone());
        Pokemon::append_moves(result, ":egg:", "Egg Moves", self.moves.by_egg.clone());
        Pokemon::append_moves(result, ":teacher:", "Tutor", self.moves.by_tutor.clone());
        Pokemon::append_moves(
            result,
            ":question:",
            "Learned in Game through level up, but not here",
            self.moves
                .by_level_up
                .iter()
                .filter(|x| {
                    self.moves
                        .by_pokerole_rank
                        .iter()
                        .all(|learn| learn.name.to_lowercase() != x.to_lowercase())
                })
                .cloned()
                .collect(),
        );
    }
}

impl Pokemon {
    pub fn build_move_string(&self, emoji: String) -> impl Into<String> {
        let mut result = self.header_string(emoji);
        self.filter_moves(
            &mut result,
            emoji::RANK_BRONZE,
            "Bronze",
            |x: &PokemonMoveLearnedByRank| x.rank == MysteryDungeonRank::Bronze,
        );
        self.filter_moves(
            &mut result,
            emoji::RANK_SILVER,
            "Silver",
            |x: &PokemonMoveLearnedByRank| x.rank == MysteryDungeonRank::Silver,
        );
        self.filter_moves(
            &mut result,
            emoji::RANK_GOLD,
            "Gold",
            |x: &PokemonMoveLearnedByRank| x.rank == MysteryDungeonRank::Gold,
        );
        self.filter_moves(
            &mut result,
            emoji::RANK_PLATINUM,
            "Platinum",
            |x: &PokemonMoveLearnedByRank| x.rank == MysteryDungeonRank::Platinum,
        );
        self.filter_moves(
            &mut result,
            emoji::RANK_DIAMOND,
            "Diamond",
            |x: &PokemonMoveLearnedByRank| x.rank == MysteryDungeonRank::Diamond,
        );

        result
    }
    fn filter_moves<F>(&self, result: &mut String, emoji: &str, title: &str, filter: F)
    where
        F: Fn(&PokemonMoveLearnedByRank) -> bool,
    {
        let moves = self
            .moves
            .by_pokerole_rank
            .iter()
            .filter(|x| filter(x))
            .map(|x| x.name.clone())
            .collect::<Vec<String>>();

        Pokemon::append_moves(result, emoji, title, moves);
    }

    fn append_moves(result: &mut String, emoji: &str, title: &str, moves: Vec<String>) {
        let text = moves.join("  |  ");

        if text.is_empty() {
            return;
        }

        result.push_str(emoji);
        result.push_str(" **");
        result.push_str(title);
        result.push_str("**\n");
        result.push_str(&text);
        result.push_str("\n\n");
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize)]
pub enum ApiIssueType {
    FoundNothing,
    Form,
    IsLegendary,
}

fn special_mon_to_api_id(name: &str) -> Option<PokemonApiId> {
    // These usually have multiple forms, between which we don't differentiate inside the bot.
    // Take a look at how meowstic is set up (both this codebase and in GameData)
    //    in case any of these need to be actively separated due to stat or move pool differences
    match name {
        "Alcremie" => Some(PokemonApiId(869)),
        "Indeedee" => Some(PokemonApiId(876)),
        "Mimikyu" => Some(PokemonApiId(778)),
        "Morpeko" => Some(PokemonApiId(877)),
        "Greninja" => Some(PokemonApiId(658)),
        "Greninja (BBF Form)" => Some(PokemonApiId(10116)),
        "Darumaka" => Some(PokemonApiId(554)),
        "Aegislash" => Some(PokemonApiId(681)),
        "Aegislash (Blade Form)" => Some(PokemonApiId(10026)),
        "Basculin" => Some(PokemonApiId(550)),
        "Florges" => Some(PokemonApiId(671)),
        "Eiscue" => Some(PokemonApiId(875)),
        "Eiscue (No Ice Form)" => Some(PokemonApiId(10185)),
        "Wormadam (Grass Form)" => Some(PokemonApiId(413)),
        "Wormadam (Ground Form)" => Some(PokemonApiId(10004)),
        "Wormadam (Steel Form)" => Some(PokemonApiId(10005)),
        "Rotom (Dex Form)" => Some(PokemonApiId(479)),
        "Wishiwashi" => Some(PokemonApiId(746)),
        "Wishiwashi (Swarm Form)" => Some(PokemonApiId(10127)),
        "Flabebe" => Some(PokemonApiId(669)),
        "Floette" => Some(PokemonApiId(670)),
        "Minior" => Some(PokemonApiId(774)),
        "Minior Core" => Some(PokemonApiId(10136)),
        "Darmanitan" => Some(PokemonApiId(555)),
        "Darmanitan (Zen Form)" => Some(PokemonApiId(10017)),
        "Galarian Darmanitan" => Some(PokemonApiId(10177)),
        "Galarian Darmanitan (Galarian Zen Form)" => Some(PokemonApiId(10178)),
        "Charizard (Mega X Form)" => Some(PokemonApiId(10034)),
        "Charizard (Mega Y Form)" => Some(PokemonApiId(10035)),
        "Dudunsparce" => Some(PokemonApiId(982)),
        "Maushold" => Some(PokemonApiId(925)),
        "Tatsugiri" => Some(PokemonApiId(978)),
        "Ogerpon" => Some(PokemonApiId(1017)),
        "Gimmighoul" => Some(PokemonApiId(999)),
        "Terapagos" => Some(PokemonApiId(1024)),
        "Palafin" => Some(PokemonApiId(964)),
        "Squawkabilly" => Some(PokemonApiId(931)),
        _ => None,
    }
}

impl Pokemon {
    fn try_find<'a>(
        name: &str,
        api: &'a HashMap<String, PokemonApiData>,
    ) -> (Option<ApiIssueType>, Option<&'a PokemonApiData>) {
        if let Some(value) = api.get(name) {
            return (None, Some(value));
        }

        if let Some(api_id) = special_mon_to_api_id(name) {
            return (None, api.values().find(|x| x.pokemon_id == api_id));
        }

        let fixed_name = name
            .replace('\'', "’") // Fixes Farfetch'd and Sirfetch'd
            .replace("Nidoran M", "Nidoran♂")
            .replace("Nidoran F", "Nidoran♀")
            .replace("Mime Jr", "Mime Jr.")
            .replace("Ho-oh", "Ho-Oh")
            .replace("Pumpkaboo", "Average Pumpkaboo")
            .replace("Gourgeist", "Average Gourgeist");
        if let Some(value) = api.get(&fixed_name) {
            return (None, Some(value));
        }
        let mut options: Vec<String> = api
            .keys()
            .filter(|x| x.contains(fixed_name.split(' ').collect::<Vec<&str>>()[0]))
            .cloned()
            .collect();
        // HashMap keys come in a random order. Sorting by ID keeps the fallback below stable
        // across restarts and prefers base species, which have lower IDs than their other forms.
        options.sort_by_key(|x| (api[x].pokemon_id.0, x.clone()));

        if options.is_empty() {
            warn!("Found no matches for {}", fixed_name);
            return (Some(ApiIssueType::FoundNothing), None);
        }

        if options.len() == 1 {
            return (None, api.get(options.first().unwrap()));
        }

        if fixed_name.contains("Form)") {
            // What we want is between "<name> (" and " Form)". Bet we can search the keys for that and find a unique match.
            let form = fixed_name.split('(').collect::<Vec<&str>>()[1].replace(" Form)", "");
            let form_options: Vec<String> = options
                .iter()
                .filter(|x| x.contains(&form) && !x.contains("Gigantamax"))
                .map(|x| x.to_owned())
                .collect();

            if form_options.len() == 1 {
                return (None, api.get(form_options.first().unwrap()));
            }
        }

        warn!("Found multiple matches for {}", name);

        (Some(ApiIssueType::Form), api.get(options.first().unwrap()))
    }

    fn get_api_entry<'a>(
        name: &str,
        api: &'a HashMap<String, PokemonApiData>,
        regional_variant: &Option<RegionalVariant>,
    ) -> (Option<ApiIssueType>, Option<&'a PokemonApiData>) {
        match regional_variant {
            None => Pokemon::try_find(name, api),
            Some(variant) => {
                // We can either replace <pokemon name>(Galarian Form) with Galarian <Pokemon name>
                // Or search for the respective form by using the <pokemon name> and form_id.
                // pokemon.csv maps pokemon-id to pokedex #, that way we could figure out how many forms a specific mon has and what they are called
                match variant {
                    RegionalVariant::Alola => Pokemon::try_find(
                        &(String::from("Alolan ")
                            + name.split(" (Alolan Form)").collect::<Vec<&str>>()[0]),
                        api,
                    ),
                    RegionalVariant::Galar => Pokemon::try_find(
                        &(String::from("Galarian ")
                            + name.split(" (Galarian Form)").collect::<Vec<&str>>()[0]),
                        api,
                    ),
                    RegionalVariant::Hisui => Pokemon::try_find(
                        &(String::from("Hisuian ")
                            + name.split(" (Hisuian Form)").collect::<Vec<&str>>()[0]),
                        api,
                    ),
                    RegionalVariant::Paldea => Pokemon::try_find(
                        &(String::from("Paldean ")
                            + name.split(" (Paldean Form)").collect::<Vec<&str>>()[0]),
                        api,
                    ),
                }
            }
        }
    }

    pub fn from_pokerole_data(
        raw: &RawPokerolePokemon,
        api: &HashMap<String, PokemonApiData>,
    ) -> Self {
        let regional_variant = Pokemon::parse_variant(&raw.dex_id);

        let (api_issue, api_option) = match raw.legendary {
            false => Pokemon::get_api_entry(&raw.name, api, &regional_variant),
            true => (Some(ApiIssueType::IsLegendary), None),
        };

        let moves;
        if let Some(api_data) = api_option {
            moves = LearnablePokemonMoves::create_from(
                raw.moves
                    .iter()
                    .map(PokemonMoveLearnedByRank::new)
                    .collect(),
                api_data
                    .learnable_moves
                    .level_up
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .collect(),
                api_data
                    .learnable_moves
                    .machine
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .collect(),
                api_data
                    .learnable_moves
                    .tutor
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .collect(),
                api_data
                    .learnable_moves
                    .egg
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .collect(),
            );
        } else {
            moves = LearnablePokemonMoves::create_from(
                raw.moves
                    .iter()
                    .map(PokemonMoveLearnedByRank::new)
                    .collect(),
                vec![],
                vec![],
                vec![],
                vec![],
            );
        }

        let (api_id, evolves_from_api_id, abilities, types) = match api_option {
            None => (
                PokemonApiId(raw.number),
                None,
                PokemonAbilities {
                    ability1: raw.ability1.clone(),
                    ability2: Pokemon::parse_ability(raw.ability2.clone()),
                    hidden_ability: Pokemon::parse_ability(raw.hidden_ability.clone()),
                    event_abilities: Pokemon::parse_ability(raw.event_abilities.clone()),
                },
                PokemonTypes::parse_types(&raw.type1, &raw.type2),
            ),
            Some(api_data) => (
                PokemonApiId(api_data.pokemon_id.0),
                api_data.evolves_from.map(|x| PokemonSpeciesId(x.0)),
                PokemonAbilities::from(&api_data.abilities),
                PokemonTypes {
                    type1: api_data.type1,
                    type2: api_data.type2,
                },
            ),
        };

        Pokemon {
            number: Some(raw.number),
            species_id: PokemonSpeciesId(api_id.0),
            is_custom: false,
            data_source: DataSource::PokeRole,
            name: raw.name.clone(),
            species_data: api_option.map(PokemonSpeciesData::from),
            evolves_from: evolves_from_api_id,
            regional_variant,
            api_issue,
            types,
            base_hp: raw.base_hp,
            strength: PokemonStat::new(raw.strength, raw.max_strength),
            dexterity: PokemonStat::new(raw.dexterity, raw.max_dexterity),
            vitality: PokemonStat::new(raw.vitality, raw.max_vitality),
            special: PokemonStat::new(raw.special, raw.max_special),
            insight: PokemonStat::new(raw.insight, raw.max_insight),
            abilities,
            height: raw.height.clone(),
            weight: raw.weight.clone(),
            moves,
        }
    }

    fn moves_from_custom(moves: &CustomPokemonMoves) -> Vec<PokemonMoveLearnedByRank> {
        let mut result = Vec::new();

        for x in moves.bronze.clone().unwrap_or_default() {
            result.push(PokemonMoveLearnedByRank {
                rank: MysteryDungeonRank::Bronze,
                name: x,
            })
        }
        for x in moves.silver.clone().unwrap_or_default() {
            result.push(PokemonMoveLearnedByRank {
                rank: MysteryDungeonRank::Silver,
                name: x.clone(),
            })
        }
        for x in moves.gold.clone().unwrap_or_default() {
            result.push(PokemonMoveLearnedByRank {
                rank: MysteryDungeonRank::Gold,
                name: x,
            })
        }
        for x in moves.platinum.clone().unwrap_or_default() {
            result.push(PokemonMoveLearnedByRank {
                rank: MysteryDungeonRank::Platinum,
                name: x,
            })
        }
        for x in moves.diamond.clone().unwrap_or_default() {
            result.push(PokemonMoveLearnedByRank {
                rank: MysteryDungeonRank::Diamond,
                name: x,
            })
        }

        result
    }

    pub fn from_custom_data(
        raw: &CustomPokemon,
        api: &HashMap<String, PokemonApiData>,
    ) -> Result<Self, DataParsingError> {
        let regional_variant = raw.variant;

        if raw.species_id.is_some_and(|x| x.0 < 50000) {
            return Err(DataParsingError::from("Custom ID is smaller than 50.000."));
        }

        let api_issue;
        let api_option;
        if let Some(api_id) = raw.api_id {
            api_issue = None;
            api_option = api.values().find(|x| x.pokemon_id == api_id);
        } else if raw.species_id.is_some() {
            // Fully custom. Searching by name could match an unrelated Pokémon, e.g. any "Iron ...".
            api_issue = None;
            api_option = None;
        } else {
            (api_issue, api_option) = Pokemon::get_api_entry(&raw.name, api, &regional_variant);
        }

        if api_option.is_none() && raw.species_id.is_none() {
            return Err(DataParsingError::from(
                "Unable to find a PokeAPI variant for non-custom Pokemon".to_string(),
            ));
        }

        if let Some(api_data) = api_option {
            let moves = LearnablePokemonMoves::create_from(
                Pokemon::moves_from_custom(&raw.moves),
                api_data
                    .learnable_moves
                    .level_up
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .collect(),
                api_data
                    .learnable_moves
                    .machine
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .chain(raw.moves.tm.to_owned().unwrap_or_default())
                    .collect(),
                api_data
                    .learnable_moves
                    .tutor
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .chain(raw.moves.tutor.to_owned().unwrap_or_default())
                    .collect(),
                api_data
                    .learnable_moves
                    .egg
                    .iter()
                    .map(|x| x.move_name.to_owned())
                    .chain(raw.moves.egg.to_owned().unwrap_or_default())
                    .collect(),
            );

            let type1 = raw.type1_override.unwrap_or(api_data.type1);
            let type2 = if raw.type1_override.is_some() {
                raw.type2_override
            } else {
                api_data.type2
            };

            let abilities = if let Some(ability1) = &raw.ability1_override {
                PokemonAbilities {
                    ability1: ability1.clone(),
                    ability2: raw.ability2_override.clone(),
                    hidden_ability: raw.ability_hidden_override.clone(),
                    event_abilities: None,
                }
            } else {
                PokemonAbilities::from(&api_data.abilities)
            };

            let evolves_from = raw.evolves_from_override.or_else(|| {
                if raw.species_id.is_some() {
                    None
                } else {
                    api_data.evolves_from.map(|x| PokemonSpeciesId(x.0))
                }
            });

            let height = if let Some(height) = raw.height_override_in_meters {
                Height::from_meters(height)
            } else {
                api_data.height.clone()
            };

            let weight = if let Some(weight) = raw.weight_override_in_kilograms {
                Weight::from_kilograms(weight)
            } else {
                api_data.weight.clone()
            };

            Ok(Pokemon {
                number: raw.number,
                species_id: raw
                    .species_id
                    .unwrap_or(PokemonSpeciesId(api_data.pokemon_id.0)),
                is_custom: raw.species_id.is_some(),
                data_source: DataSource::Custom,
                name: raw.name.clone(),
                species_data: Some(PokemonSpeciesData::from(api_data)),
                regional_variant,
                api_issue,
                evolves_from,
                types: PokemonTypes { type1, type2 },
                base_hp: raw.base_hp,
                strength: PokemonStat::from_str(&raw.strength)?,
                dexterity: PokemonStat::from_str(&raw.dexterity)?,
                vitality: PokemonStat::from_str(&raw.vitality)?,
                special: PokemonStat::from_str(&raw.special)?,
                insight: PokemonStat::from_str(&raw.insight)?,
                abilities,
                height,
                weight,
                moves,
            })
        } else {
            let Some(species_id) = raw.species_id else {
                return Err(DataParsingError::from(
                    "Pokemon was missing both api_id and species_id",
                ));
            };

            let moves = LearnablePokemonMoves::create_from(
                Self::moves_from_custom(&raw.moves),
                Vec::new(),
                raw.moves.tm.to_owned().unwrap_or_default(),
                raw.moves.tutor.to_owned().unwrap_or_default(),
                raw.moves.egg.to_owned().unwrap_or_default(),
            );

            let Some(type1) = raw.type1_override else {
                return Err(DataParsingError::from(
                    "Custom Pokemon without api_id needs type1_override to be set.",
                ));
            };

            let type2 = raw.type2_override;

            let Some(ability1) = &raw.ability1_override else {
                return Err(DataParsingError::from(
                    "Custom Pokemon without api_id needs ability1_override to be set.",
                ));
            };

            let abilities = PokemonAbilities {
                ability1: ability1.clone(),
                ability2: raw.ability2_override.clone(),
                hidden_ability: raw.ability_hidden_override.clone(),
                event_abilities: None,
            };

            let evolves_from = raw.evolves_from_override;

            let Some(height) = raw.height_override_in_meters else {
                return Err(DataParsingError::from(
                    "Custom Pokemon without api_id needs height_override_in_meters to be set.",
                ));
            };
            let height = Height::from_meters(height);

            let Some(weight) = raw.weight_override_in_kilograms else {
                return Err(DataParsingError::from(
                    "Custom Pokemon without api_id needs weight_override_in_kilograms to be set.",
                ));
            };
            let weight = Weight::from_kilograms(weight);

            Ok(Pokemon {
                number: raw.number,
                species_id,
                is_custom: true,
                data_source: DataSource::Custom,
                name: raw.name.clone(),
                species_data: None,
                regional_variant,
                api_issue: None,
                evolves_from,
                types: PokemonTypes { type1, type2 },
                base_hp: raw.base_hp,
                strength: PokemonStat::from_str(&raw.strength)?,
                dexterity: PokemonStat::from_str(&raw.dexterity)?,
                vitality: PokemonStat::from_str(&raw.vitality)?,
                special: PokemonStat::from_str(&raw.special)?,
                insight: PokemonStat::from_str(&raw.insight)?,
                abilities,
                height,
                weight,
                moves,
            })
        }
    }

    fn parse_variant(dex_id: &str) -> Option<RegionalVariant> {
        if dex_id.contains('A') {
            return Some(RegionalVariant::Alola);
        }
        if dex_id.contains('G') {
            return Some(RegionalVariant::Galar);
        }
        if dex_id.contains('H') {
            return Some(RegionalVariant::Hisui);
        }
        if dex_id.contains('P') {
            return Some(RegionalVariant::Paldea);
        }

        None
    }

    fn parse_ability(raw: String) -> Option<String> {
        if raw.is_empty() {
            return None;
        }

        Some(raw)
    }

    pub fn build_stats_string(&self, emoji: String) -> String {
        let mut result = self.header_string(emoji);
        result.push_str(&std::format!("{}   |   {}\n", self.height, self.weight));
        result.push_str("**Type**: ");
        result.push_str(std::format!("{}", self.types.type1).as_str());
        if let Some(type2) = self.types.type2 {
            result.push_str(std::format!(" / {}", type2).as_str())
        }
        result.push('\n');

        result.push_str(&std::format!("**Base HP**: {}\n", self.base_hp));

        self.strength.append_stat_string(&mut result, "Strength");
        self.dexterity.append_stat_string(&mut result, "Dexterity");
        self.vitality.append_stat_string(&mut result, "Vitality");
        self.special.append_stat_string(&mut result, "Special");
        self.insight.append_stat_string(&mut result, "Insight");

        result.push_str("**Ability**: ");
        result.push_str(&self.abilities.ability1);
        if let Some(ability2) = &self.abilities.ability2 {
            result.push_str(&std::format!(" / {}", ability2))
        }

        if let Some(hidden) = &self.abilities.hidden_ability {
            result.push_str(&std::format!(" ({})", hidden))
        }

        if let Some(event) = &self.abilities.event_abilities {
            result.push_str(&std::format!(" ({})", event))
        }

        result
    }
}

#[derive(Debug, Clone)]
pub struct PokemonStat {
    pub min: u8,
    pub max: u8,
}

impl PokemonStat {
    fn new(min: u8, max: u8) -> Self {
        PokemonStat { min, max }
    }

    fn from_str(raw: &str) -> Result<Self, DataParsingError> {
        let Some((min, max)) = raw.split_once('/') else {
            return Err(DataParsingError::from(format!(
                "Stat \"{raw}\" does not follow the format min/max"
            )));
        };
        let parse = |x: &str| {
            u8::from_str(x)
                .map_err(|e| DataParsingError::from(format!("Cannot parse stat \"{raw}\": {e}")))
        };
        let min = parse(min)?;
        let max = parse(max)?;
        if min > max {
            return Err(DataParsingError::from(format!(
                "Stat \"{raw}\" has a minimum above its maximum"
            )));
        }

        Ok(PokemonStat::new(min, max))
    }

    pub fn append_stat_string(&self, result: &mut String, stat_name: &str) {
        result.push_str(&std::format!("**{}**: ", stat_name));

        for _ in 0..self.min {
            result.push(emoji::DOT_FILLED);
        }
        for _ in 0..self.max - self.min {
            result.push(emoji::DOT_EMPTY);
        }

        result.push_str(&std::format!(" `{}/{}`\n", self.min, self.max));
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Height {
    pub meters: f32,
    pub feet: f32,
}

impl fmt::Display for Height {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}m / {:.2}ft", self.meters, self.feet)
    }
}

impl Height {
    pub fn from_meters(meters: f32) -> Self {
        Self {
            meters,
            feet: meters * 3.28084,
        }
    }

    pub fn scale(&self, percentage: u8) -> Height {
        Height {
            meters: self.meters * (percentage as f32 * 0.01),
            feet: self.feet * (percentage as f32 * 0.01),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Weight {
    pub kilograms: f32,
    pub pounds: f32,
}

impl fmt::Display for Weight {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1}kg / {:.1}lbs", self.kilograms, self.pounds)
    }
}

impl Weight {
    pub fn from_kilograms(kilograms: f32) -> Self {
        Self {
            kilograms,
            pounds: kilograms * 2.20462,
        }
    }

    pub fn scale(&self, percentage: u8) -> Weight {
        let factor = (percentage as f32 * 0.01).powi(2);

        Weight {
            kilograms: self.kilograms * factor,
            pounds: self.pounds * factor,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LearnablePokemonMoves {
    pub by_pokerole_rank: Vec<PokemonMoveLearnedByRank>,
    pub by_level_up: Vec<String>,
    pub by_machine: Vec<String>,
    pub by_tutor: Vec<String>,
    pub by_egg: Vec<String>,
}

impl LearnablePokemonMoves {
    pub fn create_from(
        by_pokerole_rank: Vec<PokemonMoveLearnedByRank>,
        by_level_up: Vec<String>,
        by_machine: Vec<String>,
        by_tutor: Vec<String>,
        by_egg: Vec<String>,
    ) -> Self {
        let mut result = LearnablePokemonMoves {
            by_pokerole_rank,
            by_level_up,
            by_machine,
            by_tutor,
            by_egg,
        };

        result.by_pokerole_rank.sort_by(|a, b| a.name.cmp(&b.name));
        result.by_level_up.sort();
        result.by_machine.sort();
        result.by_tutor.sort();
        result.by_egg.sort();

        result
    }
}

#[derive(Debug, Clone)]
pub struct PokemonMoveLearnedByRank {
    pub rank: MysteryDungeonRank,
    pub name: String,
}

impl PokemonMoveLearnedByRank {
    pub fn new(raw: &RawPokemonMoveLearnedByLevelUp) -> Self {
        let rank = match raw.learned {
            PokeRoleRank::Starter => MysteryDungeonRank::Bronze,
            PokeRoleRank::Beginner => MysteryDungeonRank::Bronze,
            PokeRoleRank::Amateur => MysteryDungeonRank::Silver,
            PokeRoleRank::Ace => MysteryDungeonRank::Gold,
            PokeRoleRank::Pro => MysteryDungeonRank::Platinum,
            PokeRoleRank::Master => MysteryDungeonRank::Diamond,
            PokeRoleRank::Champion => MysteryDungeonRank::Diamond,
        };

        PokemonMoveLearnedByRank {
            rank,
            name: raw.name.clone(),
        }
    }
}
