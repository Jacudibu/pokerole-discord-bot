//! The "Roll again!" button below `/r` and `/roll` results.
//!
//! The button stores its dice in the custom id, so it keeps working after restarts and on old messages.
//! The id format (`roll-dice_2d8+3`) must stay stable for that reason.

use crate::button_building::create_button;
use crate::dice_rolls::render_roll;
use backend::rolls::dice::{self, DiceQuery, ParseQueryError};
use pokerole_discord_bot::Error;
use rand::Rng;
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateButton,
    CreateInteractionResponse, CreateInteractionResponseMessage,
};

const CUSTOM_ID_PREFIX: &str = "roll-dice_";

/// The button which rolls the same dice again.
pub fn button(query: &DiceQuery) -> CreateButton {
    create_button("Roll again!", &custom_id(query), false)
}

pub fn is_roll_again(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && interaction.data.custom_id.starts_with(CUSTOM_ID_PREFIX)
}

pub async fn handle(ctx: &Context, interaction: &ComponentInteraction) -> Result<(), Error> {
    let response = match roll_again(&interaction.data.custom_id, &mut rand::rng()) {
        Ok(message) => CreateInteractionResponseMessage::new().content(message),
        Err(e) => {
            log::warn!(
                "Unable to parse roll again button '{}': {}",
                interaction.data.custom_id,
                e
            );
            CreateInteractionResponseMessage::new()
                .ephemeral(true)
                .content("This button is broken, sorry! Please use /r instead.")
        }
    };

    interaction
        .create_response(ctx, CreateInteractionResponse::Message(response))
        .await?;
    Ok(())
}

/// Rolls the dice stored in the custom id of a button and renders the result.
fn roll_again(custom_id: &str, rng: &mut impl Rng) -> Result<String, ParseQueryError> {
    let query = parse_custom_id(custom_id)?;
    Ok(render_roll(&query.roll(rng)))
}

fn custom_id(query: &DiceQuery) -> String {
    format!(
        "{CUSTOM_ID_PREFIX}{}d{}+{}",
        query.amount, query.sides, query.flat_addition
    )
}

fn parse_custom_id(custom_id: &str) -> Result<DiceQuery, ParseQueryError> {
    let query = custom_id
        .strip_prefix(CUSTOM_ID_PREFIX)
        .ok_or(ParseQueryError::Unparseable)?;
    dice::parse_query(query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend::rolls::dice::DEFAULT_CRIT_DIE_COUNT;

    fn query(amount: u8, sides: u8, flat_addition: u8) -> DiceQuery {
        DiceQuery::new(
            Some(amount),
            Some(sides),
            Some(flat_addition),
            Some(DEFAULT_CRIT_DIE_COUNT),
        )
    }

    #[test]
    fn custom_id_format_is_stable() {
        // Buttons on old messages still use this format.
        assert_eq!("roll-dice_2d8+3", custom_id(&query(2, 8, 3)));
        assert_eq!("roll-dice_1d6+0", custom_id(&query(1, 6, 0)));
    }

    #[test]
    fn custom_id_roundtrips() {
        for query in [query(1, 6, 0), query(2, 8, 3), query(100, 100, 100)] {
            assert_eq!(Ok(query), parse_custom_id(&custom_id(&query)));
        }
    }

    #[test]
    fn broken_custom_ids_are_errors_instead_of_panics() {
        assert!(parse_custom_id("roll-dice_").is_err());
        assert!(parse_custom_id("roll-dice_abc").is_err());
        assert!(parse_custom_id("roll-dice_1d6+1+1").is_err());
        assert_eq!(
            Err(ParseQueryError::TooFewSides),
            parse_custom_id("roll-dice_3d1+0")
        );
        assert!(parse_custom_id("something-else_1d6+0").is_err());
    }

    #[test]
    fn rolls_the_stored_dice() {
        let message = roll_again("roll-dice_2d8+3", &mut rand::rng()).unwrap();
        assert!(message.starts_with("2d8+3 — "), "{message}");
    }
}
