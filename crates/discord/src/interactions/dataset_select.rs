//! The menu which switches the game dataset below `/stats`, only shown outside of servers.
//!
//! The custom id and values must stay stable, as old messages keep their menus.

use crate::Error;
use crate::commands::stats::build_stats_response;
use crate::data::Data;
use crate::persistence::{get_user_active_data_source_id, get_user_data_sources};
use backend::data_source::select_data_source;
use backend::errors::ParseError;
use game_data::MultiSourceGameData;
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, GuildId, UserId,
};
use sqlx::{Pool, Sqlite};

const CUSTOM_ID: &str = "select-dataset";
/// Part of the values, naming the message which gets updated.
const STATS: &str = "stats";

/// `None` in servers, or if the user has nothing to choose from.
pub async fn dataset_selector(
    game_data: &MultiSourceGameData,
    user_id: UserId,
    guild_id: Option<GuildId>,
    database: &Pool<Sqlite>,
    pokemon_name: &str,
) -> Option<CreateActionRow> {
    if guild_id.is_some() {
        return None;
    }

    let user_id = user_id.get() as i64;
    let data_sources = get_user_data_sources(database, game_data, user_id).await;
    if data_sources.len() <= 1 {
        return None;
    }

    let active_id = get_user_active_data_source_id(database, user_id).await;
    let placeholder = data_sources
        .iter()
        .find(|source| source.id == active_id)
        .map_or_else(|| "None".to_string(), |source| source.name.clone());
    let options = data_sources
        .into_iter()
        .filter(|source| source.id != active_id)
        .map(|source| {
            let value = format!("{}_{STATS}_{pokemon_name}", source.id);
            CreateSelectMenuOption::new(source.name, value)
        })
        .collect();

    Some(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(CUSTOM_ID, CreateSelectMenuKind::String { options })
            .placeholder(placeholder),
    ))
}

pub fn is_dataset_select(interaction: &ComponentInteraction) -> bool {
    interaction.data.custom_id == CUSTOM_ID
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        return Ok(());
    };
    let (data_source_id, name) = values
        .first()
        .and_then(|value| parse_value(value))
        .ok_or_else(|| ParseError::new(format!("Unexpected dataset selection: {values:?}")))?;

    let user_id = interaction.user.id.get() as i64;
    select_data_source(&data.database, user_id, data_source_id).await?;

    let (content, components) = build_stats_response(
        ctx,
        &data.game,
        interaction.user.id,
        interaction.guild_id,
        &data.database,
        &name,
    )
    .await?;
    let message = CreateInteractionResponseMessage::new()
        .content(content)
        .components(components);
    interaction
        .create_response(ctx, CreateInteractionResponse::UpdateMessage(message))
        .await?;
    Ok(())
}

/// The dataset id and the name of the Pokémon.
fn parse_value(value: &str) -> Option<(i64, String)> {
    let mut parts = value.split('_');
    let id = parts.next()?.parse().ok()?;
    let (command, name) = (parts.next()?, parts.next()?);
    (command == STATS && parts.next().is_none()).then(|| (id, name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_parsed() {
        assert_eq!(
            Some((42, "pikachu".to_string())),
            parse_value("42_stats_pikachu")
        );
        assert_eq!(None, parse_value("42_stats"));
        assert_eq!(None, parse_value("42_other_pikachu"));
    }
}
