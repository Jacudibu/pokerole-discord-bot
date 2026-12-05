use crate::parser::custom_data::custom_potion::CustomPotion;

#[derive(Debug, Clone)]
pub struct Potion {
    pub name: String,
    pub description: String,
    pub effect: String,
    pub recipes: Vec<String>,
}

impl Potion {
    pub fn from_custom_data(raw: CustomPotion) -> Self {
        Potion {
            name: raw.name,
            description: raw.description,
            effect: raw.effect,
            recipes: raw.recipes,
        }
    }
}
