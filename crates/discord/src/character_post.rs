//! The character post: the message which shows a character's sheet and is updated on changes.

use crate::PoiseContext;
use crate::character_stats::GenericCharacterStats;
use crate::data::Data;
use crate::game_data_lookup::GameDataLookup;
use crate::pokemon_types::RegularPokemonTypes;
use crate::{emoji, error_handling};
use backend::character::evolution::get_usual_evolution_stage_for_level;
use backend::character::level::{calculate_current_experience, calculate_level_from_experience};
use backend::character::limit_breaks::load_limit_break_rule;
use backend::character::post::post_owner;
use backend::character::purchases::DEFAULT_BACKPACK_SLOTS;
use backend::character::stats::available_combat_points;
use game_data::enums::{Gender, MysteryDungeonRank};
use game_data::parser::custom_data::PokemonSpeciesId;
use game_data::pokemon::Pokemon;
use game_data::{GameData, MultiSourceGameData};
use serenity::all::{
    ButtonStyle, ChannelId, Context, CreateActionRow, CreateButton, EditMessage, GuildId,
    MessageId, UserId,
};
use sqlx::{Pool, Sqlite};

struct CharacterSheet {
    message: String,
    components: Vec<CreateActionRow>,
    name: String,
    stat_channel_id: i64,
    stat_message_id: i64,
}

async fn build_character_sheet_message(
    context: &Context,
    database: &Pool<Sqlite>,
    game_data: &GameData,
    character_id: i64,
) -> Option<CharacterSheet> {
    let entry = sqlx::query!(
        "SELECT * FROM character WHERE id = ? \
                ORDER BY rowid \
                LIMIT 1",
        character_id,
    )
    .fetch_one(database)
    .await;

    let completed_quest_count = count_completed_quests(database, character_id).await;
    match entry {
        Ok(record) => {
            let level = calculate_level_from_experience(record.experience);
            let experience = calculate_current_experience(record.experience);
            let rank = MysteryDungeonRank::from_level(level as u8);
            // A missing species must not panic: this also runs in background tasks.
            let Some(pokemon) = u16::try_from(record.species_api_id)
                .ok()
                .and_then(|id| game_data.pokemon_by_database_id.get(&PokemonSpeciesId(id)))
            else {
                log::error!(
                    "Unable to update the post of character {character_id}: species {} is not part of the dataset {}.",
                    record.species_api_id,
                    game_data.name
                );
                return None;
            };
            let gender = Gender::from_phenotype(record.phenotype);
            let emoji = emoji::get_pokemon_emoji(
                context,
                database,
                record.guild_id,
                pokemon,
                &gender,
                record.is_shiny,
            )
            .await
            .unwrap_or(format!("[{}]", pokemon.name));
            let species_override_for_stats =
                if let Some(species_override_for_stats) = record.species_override_for_stats {
                    let species_override_for_stats = game_data
                        .pokemon_by_database_id
                        .get(&PokemonSpeciesId(species_override_for_stats as u16))?;

                    format!(
                        " | [Override: Using base stats for {}]",
                        species_override_for_stats.name
                    )
                } else {
                    String::new()
                };

            let type_emojis = if let Some(type2) = pokemon.types.type2 {
                format!(
                    "{}/{}",
                    emoji::type_to_emoji(&pokemon.types.type1),
                    emoji::type_to_emoji(&type2)
                )
            } else {
                emoji::type_to_emoji(&pokemon.types.type1).to_string()
            };

            let pokemon_evolution_form_for_stats = get_usual_evolution_stage_for_level(
                level,
                pokemon,
                game_data,
                record.species_override_for_stats,
            );
            let combat_stats = GenericCharacterStats::from_combat(
                pokemon_evolution_form_for_stats,
                record.stat_strength,
                record.stat_dexterity,
                record.stat_vitality,
                record.stat_special,
                record.stat_insight,
            );

            let social_stats = GenericCharacterStats::from_social(
                record.stat_tough,
                record.stat_cool,
                record.stat_beauty,
                record.stat_cute,
                record.stat_clever,
            );

            let ability_list = pokemon
                .abilities
                .build_simple_ability_list(record.is_hidden_ability_unlocked, false);

            let retired_or_not = if record.is_retired { "[RETIRED]" } else { "" };

            let wallet_content = sqlx::query!(
                "
SELECT currency_character.amount as amount, currency.emoji AS emoji
    FROM currency_character
JOIN currency
    ON currency.id = currency_character.currency_id
WHERE character_id = ?
ORDER BY currency.id",
                character_id
            )
            .fetch_all(database)
            .await;

            let wallet_content_string = if let Ok(wallet_content) = wallet_content {
                wallet_content
                    .iter()
                    .filter(|x| x.amount > 0)
                    .map(|x| format!("\n{} {}", x.amount, x.emoji))
                    .collect()
            } else {
                String::new()
            };

            let mut tera_charges = String::new();
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Bug, record.tera_unlocked_bug, record.tera_used_bug);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Dark, record.tera_unlocked_dark, record.tera_used_dark);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Dragon, record.tera_unlocked_dragon, record.tera_used_dragon);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Electric, record.tera_unlocked_electric, record.tera_used_electric);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Fairy, record.tera_unlocked_fairy, record.tera_used_fairy);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Fire, record.tera_unlocked_fire, record.tera_used_fire);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Fighting, record.tera_unlocked_fighting, record.tera_used_fighting);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Flying, record.tera_unlocked_flying, record.tera_used_flying);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Ghost, record.tera_unlocked_ghost, record.tera_used_ghost);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Grass, record.tera_unlocked_grass, record.tera_used_grass);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Ground, record.tera_unlocked_ground, record.tera_used_ground);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Ice, record.tera_unlocked_ice, record.tera_used_ice);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Normal, record.tera_unlocked_normal, record.tera_used_normal);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Poison, record.tera_unlocked_poison, record.tera_used_poison);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Psychic, record.tera_unlocked_psychic, record.tera_used_psychic);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Rock, record.tera_unlocked_rock, record.tera_used_rock);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Steel, record.tera_unlocked_steel, record.tera_used_steel);
            #[rustfmt::skip] append_tera_charges(&mut tera_charges, RegularPokemonTypes::Water, record.tera_unlocked_water, record.tera_used_water);

            if !tera_charges.is_empty() {
                tera_charges.insert_str(0, "### Terastallization Charges\n");
            }

            let mut message = format!(
                "\
## {} {} {} {}
**Level {}** `({} / 100)`
{}
### Stats {}{}
```
{}
{}
```
### Abilities
{}{}### Statistics
{} Backpack Slots: {}\n\n",
                rank.emoji_string(),
                record.name,
                emoji,
                retired_or_not,
                level,
                experience,
                wallet_content_string,
                type_emojis,
                species_override_for_stats,
                combat_stats.build_string(),
                social_stats.build_string(),
                ability_list,
                tera_charges,
                emoji::BACKPACK,
                record.backpack_upgrade_count + DEFAULT_BACKPACK_SLOTS,
            );

            if completed_quest_count > 0 {
                message.push_str(&format!(
                    "{} Completed Quests: {}\n",
                    emoji::TROPHY,
                    completed_quest_count
                ));
            }

            if record.total_spar_count > 0 {
                message.push_str(&format!(
                    "{} Total Sparring Sessions: {}\n",
                    emoji::FENCING,
                    record.total_spar_count
                ));
            }

            if record.total_new_player_tour_count > 0 {
                message.push_str(&format!(
                    "{} Given tours: {}\n",
                    emoji::TICKET,
                    record.total_new_player_tour_count
                ));
            }

            if record.total_new_player_combat_tutorial_count > 0 {
                message.push_str(&format!(
                    "{} Given combat tutorials: {}\n",
                    emoji::CROSSED_SWORDS,
                    record.total_new_player_combat_tutorial_count
                ));
            }

            let limit_break_rule = match load_limit_break_rule(database, record.guild_id).await {
                Ok(rule) => rule,
                Err(e) => {
                    log::error!("Unable to update the post of character {character_id}: {e}");
                    return None;
                }
            };
            let remaining_combat_points = available_combat_points(level)
                - combat_stats.calculate_invested_stat_points(limit_break_rule);
            let remaining_social_points = rank.social_stat_points() as i64
                - social_stats.calculate_invested_stat_points(limit_break_rule);

            let mut components = Vec::new();
            if remaining_combat_points + remaining_social_points > 0 {
                let mut action_row = Vec::new();
                if remaining_combat_points > 0 {
                    action_row.push(
                        CreateButton::new(format!("ce_initialize_combat_{}", character_id))
                            .label(format!("{} Remaining Stat Points", remaining_combat_points))
                            .style(ButtonStyle::Primary),
                    );
                }
                if remaining_social_points > 0 {
                    action_row.push(
                        CreateButton::new(format!("ce_initialize_social_{}", character_id))
                            .label(format!(
                                "{} Remaining Social Points",
                                remaining_social_points
                            ))
                            .style(ButtonStyle::Primary),
                    )
                }

                components.push(CreateActionRow::Buttons(action_row));
            }
            if completed_quest_count > 0 {
                let mut quest_history_button_row = Vec::new();
                quest_history_button_row.push(
                    CreateButton::new(format!("quest-history_{}", character_id))
                        .label("Show Quest History")
                        .style(ButtonStyle::Secondary),
                );
                components.push(CreateActionRow::Buttons(quest_history_button_row));
            }

            Some(CharacterSheet {
                message,
                components,
                name: record.name,
                stat_channel_id: record.stat_channel_id,
                stat_message_id: record.stat_message_id,
            })
        }
        Err(_) => None,
    }
}

async fn count_completed_quests(database: &Pool<Sqlite>, character_id: i64) -> i64 {
    let result = sqlx::query!(
        "SELECT COUNT(*) as count FROM quest_completion WHERE character_id = ?",
        character_id
    )
    .fetch_optional(database)
    .await;

    if let Ok(Some(record)) = result {
        record.count
    } else {
        0
    }
}

fn append_tera_charges(
    string: &mut String,
    pokemon_type: RegularPokemonTypes,
    unlocked: i64,
    used: i64,
) {
    if unlocked > 0 {
        string.push_str(&format!(
            "- `{}/{}` {}\n",
            unlocked - used,
            unlocked,
            pokemon_type
        ));
    }
}

pub async fn update_character_post_with_serenity_context(
    context: &Context,
    guild_id: Option<GuildId>,
    channel_id: Option<ChannelId>,
    owner_id: UserId,
    data: &Data,
    character_id: i64,
) {
    let game_data = data.game.get(guild_id, owner_id, &data.database).await;
    if let Some(sheet) =
        build_character_sheet_message(context, &data.database, game_data, character_id).await
    {
        edit_character_post(context, sheet, channel_id).await;
    }
}

/// Updates the character's post with the dataset of their server.
/// For background tasks, which have no user who triggered them.
pub async fn update_character_post_in_background(
    context: &Context,
    database: &Pool<Sqlite>,
    game: &MultiSourceGameData,
    character_id: i64,
) {
    let owner = match post_owner(database, character_id).await {
        Ok(owner) => owner,
        Err(e) => {
            log::error!("Unable to update the post of character {character_id}: {e}");
            return;
        }
    };
    let game_data = game
        .get(
            Some(GuildId::new(owner.guild_id as u64)),
            UserId::new(owner.user_id as u64),
            database,
        )
        .await;
    if let Some(sheet) =
        build_character_sheet_message(context, database, game_data, character_id).await
    {
        edit_character_post(context, sheet, None).await;
    }
}

/// `reply_channel_id` is where to tell the user that the post could not be updated.
async fn edit_character_post(
    context: &Context,
    sheet: CharacterSheet,
    reply_channel_id: Option<ChannelId>,
) {
    let message = context
        .http
        .get_message(
            ChannelId::from(sheet.stat_channel_id as u64),
            MessageId::from(sheet.stat_message_id as u64),
        )
        .await;
    if let Ok(mut message) = message
        && let Err(e) = message
            .edit(
                context,
                EditMessage::new()
                    .content(&sheet.message)
                    .components(sheet.components.clone()),
            )
            .await
    {
        error_handling::handle_error_during_message_edit(
            context,
            e,
            message,
            sheet.message,
            Some(sheet.components),
            sheet.name,
            reply_channel_id,
        )
        .await;
    }
}

pub async fn update_character_post_with_poise_context<'a>(ctx: &PoiseContext<'a>, id: i64) {
    update_character_post_with_serenity_context(
        ctx.serenity_context(),
        ctx.guild_id(),
        Some(ctx.channel_id()),
        ctx.author().id,
        ctx.data(),
        id,
    )
    .await;
}

/// The form of a species which the stats of a character of the given level are based on.
pub fn stats_form_of_species(
    game_data: &GameData,
    species_api_id: i64,
    level: i64,
    stat_override: Option<i64>,
) -> &Pokemon {
    let pokemon = game_data
        .pokemon_by_database_id
        .get(&PokemonSpeciesId(
            species_api_id
                .try_into()
                .expect("Should always be in valid range."),
        ))
        .expect("All Pokèmon inside the Database should have a valid API ID assigned.");

    get_usual_evolution_stage_for_level(level, pokemon, game_data, stat_override)
}

#[cfg(test)]
mod tests {
    use backend::character::stats::available_social_points;
    use game_data::enums::MysteryDungeonRank;

    /// The backend works out the social points without knowing about ranks.
    #[test]
    fn social_points_match_the_ranks() {
        for level in 1..=60_i64 {
            assert_eq!(
                MysteryDungeonRank::from_level(level as u8).social_stat_points() as i64,
                available_social_points(level),
                "level {level}"
            );
        }
    }
}
