use crate::shared::game_data::MultiSourceGameData;
use crate::shared::persistence;
use serenity::all::{
    CreateActionRow, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, GuildId,
    UserId,
};
use sqlx::{Pool, Sqlite};

pub const DATASET_SELECT_ID: &str = "select-dataset";

pub const STATS_ID: &str = "stats";

pub async fn create_dataset_selector(
    game_data: &MultiSourceGameData,
    user_id: UserId,
    guild_id: Option<GuildId>,
    database: &Pool<Sqlite>,
    item_command: &str,
    item_name: &str,
) -> Option<CreateActionRow> {
    if guild_id.is_some() {
        return None; // No context switcher while in guilds
    }

    let user_id = user_id.get() as i64;
    let data_sources = persistence::get_user_data_sources(database, game_data, user_id).await;

    if data_sources.len() <= 1 {
        return None; // Only base data is available to this user
    }

    let active_data_source = persistence::get_user_active_data_source_id(database, user_id).await;

    let mut placeholder = "None".into();
    for source in &data_sources {
        if source.id == active_data_source {
            placeholder = source.name.clone();
            break;
        }
    }

    Some(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            DATASET_SELECT_ID,
            CreateSelectMenuKind::String {
                options: data_sources
                    .into_iter()
                    .filter(|source| source.id != active_data_source)
                    .map(|x| {
                        CreateSelectMenuOption::new(
                            x.name,
                            format!("{}_{item_command}_{item_name}", x.id.to_string()),
                        )
                    })
                    .collect(),
            },
        )
        .placeholder(placeholder),
    ))
}
