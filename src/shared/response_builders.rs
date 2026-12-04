use crate::shared::game_data_lookup::GameDataLookup;
use crate::Error;
use crate::shared::game_data::MultiSourceGameData;
use crate::shared::utility::button_building;
use crate::shared::utility::dataset_selector::{STATS_ID, create_dataset_selector};
use crate::shared::{SerenityContext, emoji};
use serenity::all::{CreateActionRow, GuildId, UserId};
use sqlx::{Pool, Sqlite};

pub async fn build_poke_stats_response(
    context: &SerenityContext,
    game_data: &MultiSourceGameData,
    user_id: UserId,
    guild_id: Option<GuildId>,
    database: &Pool<Sqlite>,
    name: &String,
) -> Result<(String, Vec<CreateActionRow>), Error> {
    let pokemon = game_data
        .get_pokemon_by_name(user_id, guild_id, database, name)
        .await?;

    let emoji = emoji::get_any_pokemon_emoji_with_space(context, database, pokemon).await;

    let mut components = Vec::new();
    if let Some(data_switcher) =
        create_dataset_selector(game_data, user_id, guild_id, database, STATS_ID, name).await
    {
        components.push(data_switcher);
    };

    components.push(create_pokemon_stat_buttons(&pokemon.name.to_lowercase()));

    Ok((pokemon.build_stats_string(emoji), components))
}

fn create_pokemon_stat_buttons<'a>(name: &String) -> CreateActionRow {
    CreateActionRow::Buttons(vec![
        button_building::create_button("Abilities", format!("abilities_{}", name).as_str(), false),
        button_building::create_button(
            "Type Effectiveness",
            format!("efficiency_{}", name).as_str(),
            false,
        ),
        button_building::create_button("Moves", format!("moves_{}", name).as_str(), false),
    ])
}
