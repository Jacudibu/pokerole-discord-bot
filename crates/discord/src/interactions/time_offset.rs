//! The select menus below `/setting_time_offset`.
//!
//! The custom ids and values must stay stable, as old messages keep their menus.

use crate::commands::setting_time_offset::local_time;
use backend::errors::ParseError;
use backend::time_offset::{TimeOffset, store_time_offset};
use chrono::{DateTime, Utc};
use pokerole_discord_bot::{Data, Error};
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption,
};

const CUSTOM_ID_PREFIX: &str = "timestamp-offset_";

/// Hours and minutes.
const BEHIND_UTC: [(i64, i64); 15] = [
    (-12, 0),
    (-11, 0),
    (-10, 0),
    (-9, -30),
    (-9, 0),
    (-8, 0),
    (-7, 0),
    (-6, 0),
    (-5, 0),
    (-4, 0),
    (-3, -30),
    (-3, 0),
    (-2, 0),
    (-1, 0),
    (0, 0),
];
const AHEAD_OF_UTC: [(i64, i64); 24] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (3, 0),
    (3, 30),
    (4, 0),
    (4, 30),
    (5, 0),
    (5, 30),
    (5, 45),
    (6, 0),
    (6, 30),
    (7, 0),
    (8, 0),
    (8, 45),
    (9, 0),
    (9, 30),
    (10, 0),
    (10, 30),
    (11, 0),
    (12, 0),
    (12, 45),
    (13, 0),
    (14, 0),
];

pub fn select_menus(now: DateTime<Utc>) -> Vec<CreateActionRow> {
    vec![
        select_menu("UTC-X", &BEHIND_UTC, now),
        select_menu("UTC+X", &AHEAD_OF_UTC, now),
    ]
}

fn select_menu(name: &str, offsets: &[(i64, i64)], now: DateTime<Utc>) -> CreateActionRow {
    let options = offsets
        .iter()
        .map(|&(hours, minutes)| {
            let local = local_time(now, TimeOffset { hours, minutes });
            CreateSelectMenuOption::new(
                local.format("%v  |  %H:%M or %I:%M%P").to_string(),
                format!("{hours}_{minutes}"),
            )
        })
        .collect();

    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            format!("{CUSTOM_ID_PREFIX}{name}"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder(format!("Select your local time here ({name})")),
    )
}

pub fn is_time_offset(interaction: &ComponentInteraction) -> bool {
    interaction.data.custom_id.starts_with(CUSTOM_ID_PREFIX)
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };
    let offset = values
        .first()
        .and_then(|value| parse_value(value))
        .ok_or_else(|| ParseError::new(format!("Unexpected time offset: {values:?}")))?;

    let user_id = interaction.user.id.get() as i64;
    store_time_offset(&data.database, user_id, offset).await?;

    let message = CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .content("Successfully set your local time!");
    interaction
        .create_response(ctx, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}

fn parse_value(value: &str) -> Option<TimeOffset> {
    let (hours, minutes) = value.split_once('_')?;
    Some(TimeOffset {
        hours: hours.parse().ok()?,
        minutes: minutes.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_parsed() {
        assert_eq!(
            Some(TimeOffset {
                hours: -9,
                minutes: -30
            }),
            parse_value("-9_-30")
        );
        assert_eq!(None, parse_value("5"));
        assert_eq!(None, parse_value("a_b"));
    }
}
