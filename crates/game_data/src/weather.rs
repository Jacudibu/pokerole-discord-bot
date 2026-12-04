use crate::parser::custom_data::custom_weather::CustomWeather;

#[derive(Debug, Clone)]
pub struct Weather {
    pub name: String,
    pub description: String,
    pub effect: String,
}

impl Weather {
    pub fn from_custom_data(raw: CustomWeather) -> Weather {
        Weather {
            name: raw.name,
            description: raw.description,
            effect: raw.effect,
        }
    }
}
