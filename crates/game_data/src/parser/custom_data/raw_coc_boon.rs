use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RawCocBoon {
    pub name: String,
    pub description: String,
    pub effect: String,
}
