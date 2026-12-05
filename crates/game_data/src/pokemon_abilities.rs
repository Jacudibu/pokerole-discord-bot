use crate::pokemon_api::pokemon_api_parser::ApiPokemonAbilities;

#[derive(Debug, Clone)]
pub struct PokemonAbilities {
    pub ability1: String,
    pub ability2: Option<String>,
    pub hidden_ability: Option<String>,
    pub event_abilities: Option<String>,
}

impl From<&ApiPokemonAbilities> for PokemonAbilities {
    fn from(value: &ApiPokemonAbilities) -> Self {
        PokemonAbilities {
            ability1: value.ability1.clone(),
            ability2: value.ability2.clone(),
            hidden_ability: value.hidden.clone(),
            event_abilities: value.event.clone(),
        }
    }
}

impl PokemonAbilities {
    pub fn build_simple_ability_list(&self, include_hidden: bool, include_event: bool) -> String {
        let mut result = format!("- {}\n", self.ability1);
        if let Some(ability) = &self.ability2 {
            result.push_str(&format!("- {}\n", ability));
        }

        if include_hidden && let Some(ability) = &self.hidden_ability {
            result.push_str(&format!("- {} (Hidden)\n", ability));
        }

        if include_event && let Some(ability) = &self.event_abilities {
            result.push_str(&format!("- {} (Event)\n", ability));
        }

        result
    }
}
