use crate::shared::{PoiseContext, persistence};
use serenity::all::{
    CreateActionRow, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
};

pub const DATASET_SELECT_ID: &str = "select-dataset";

pub async fn create_dataset_selector(ctx: &PoiseContext<'_>) -> Option<CreateActionRow> {
    if ctx.guild_id().is_some() {
        return None; // No context switcher while in guilds
    }

    let user_id = ctx.author().id.get() as i64;
    let data_sources =
        persistence::get_user_data_sources(&ctx.data().database, &ctx.data().game, user_id).await;

    if data_sources.len() <= 1 {
        return None; // Only base data is available to this user
    }

    let active_data_source =
        persistence::get_user_active_data_source_id(&ctx.data().database, user_id).await;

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
                    .map(|x| CreateSelectMenuOption::new(x.name, x.id.to_string()))
                    .collect(),
            },
        )
        .placeholder(placeholder),
    ))
}
