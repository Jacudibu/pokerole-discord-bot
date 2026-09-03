use crate::shared::game_data::parser::custom_data::raw_coc_boon::RawCocBoon;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CocBoon {
    pub name: String,
    pub description: String,
    pub effect: String,
}

impl CocBoon {
    pub fn from_custom_data(raw: RawCocBoon) -> Self {
        CocBoon {
            name: raw.name,
            description: raw.description,
            effect: raw.effect,
        }
    }

    pub fn build_string(&self, suffix: &str) -> impl Into<String> + Sized {
        std::format!(
            "### {} {}\n{}\n*{}*",
            &self.name,
            &suffix,
            &self.effect,
            &self.description
        )
    }
}
