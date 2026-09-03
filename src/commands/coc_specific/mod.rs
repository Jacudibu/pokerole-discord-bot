use crate::Error;
use crate::shared::data::Data;
use poise::Command;

pub mod boon;
pub fn get_coc_commands() -> Vec<Command<Data, Error>> {
    vec![boon::boon()]
}
