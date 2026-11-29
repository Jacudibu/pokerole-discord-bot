use std::borrow::Cow;

use crate::Error;
use crate::shared::cache::{CharacterCacheItem, WalletCacheItem};
use crate::shared::data::Data;
use crate::shared::errors::{ParseError, ValidationError};
use crate::shared::game_data::pokemon::Pokemon;
use crate::shared::persistence::CurrencyEntity;
use crate::shared::utility::error_handling;
use crate::shared::{PoiseContext, persistence};
use poise::{Command, CreateReply, ReplyHandle};
use serenity::all::{CreateActionRow, Message};
use serenity::model::guild::Member;
use serenity::model::id::{GuildId, UserId};
use serenity::model::prelude::User;
use sqlx::SqliteTransaction;

mod autocompletion;

mod ability;
mod about;
mod calculate_hp_damage_modifier;
mod create_emojis;
mod create_role_reaction_post;
mod efficiency;
mod encounter;
mod item;
mod learns;
mod metronome;
mod r#move;
mod nature;
mod potion;
mod roll;
mod rule;
mod scale;
mod select_random;
mod stats;
mod status;
mod timestamp;
mod weather;

mod admin_intervention;
mod area_attack_roll;
mod attack_roll;
mod character_commands;
pub mod coc_specific;
mod edit_guild;
mod edit_rules;
mod pin_or_unpin;
mod player_info;
mod prune_emojis;
mod quest_commands;
mod say;
mod server_stats;
mod setting_time_offset;
mod store_gm_experience;
mod successive_action_roll;
mod use_gm_experience;
mod wallet_commands;

pub fn get_all_global_commands() -> Vec<Command<Data, Error>> {
    let mut result = vec![
        admin_intervention::admin_intervention(),
        edit_guild::edit_guild(),
        roll::roll(),
        roll::r(),
        r#move::poke_move(),
        ability::ability(),
        attack_roll::attack_roll(),
        area_attack_roll::area_attack_roll(),
        item::item(),
        stats::stats(),
        stats::pokemon(),
        status::status(),
        edit_rules::edit_rules(),
        rule::rule(),
        learns::learns(),
        nature::nature(),
        timestamp::timestamp(),
        weather::weather(),
        metronome::metronome(),
        efficiency::efficiency(),
        select_random::select_random(),
        player_info::player_info(),
        prune_emojis::prune_emojis(),
        scale::scale(),
        create_emojis::create_emojis(),
        encounter::encounter(),
        potion::potion(),
        calculate_hp_damage_modifier::calculate_hp_damage_modifier(),
        create_role_reaction_post::create_role_reaction_post(),
        setting_time_offset::setting_time_offset(),
        say::say(),
        successive_action_roll::successive_action_roll(),
        about::about(),
        //prune_emojis::prune_emojis(),
        server_stats::server_stats(),
        pin_or_unpin::pin_or_unpin(),
        store_gm_experience::store_gm_experience(),
        use_gm_experience::use_gm_experience(),
    ];

    for x in character_commands::get_all_commands() {
        result.push(x);
    }
    for x in wallet_commands::get_all_commands() {
        result.push(x);
    }
    for x in quest_commands::get_all_commands() {
        result.push(x);
    }

    result
}

pub async fn send_error<'a>(ctx: &PoiseContext<'a>, content: &str) -> Result<(), Error> {
    send_ephemeral_reply(ctx, content).await?;
    Ok(())
}

pub async fn send_ephemeral_reply<'a>(
    ctx: &PoiseContext<'a>,
    content: impl Into<String>,
) -> Result<ReplyHandle<'a>, serenity::Error> {
    ctx.send(CreateReply::default().content(content).ephemeral(true))
        .await
}

#[allow(clippy::too_many_arguments)]
pub fn parse_variadic_args(
    arg1: String,
    arg2: Option<String>,
    arg3: Option<String>,
    arg4: Option<String>,
    arg5: Option<String>,
    arg6: Option<String>,
    arg7: Option<String>,
    arg8: Option<String>,
    arg9: Option<String>,
) -> Vec<String> {
    let mut result = vec![arg1];
    add_if_some(&mut result, arg2);
    add_if_some(&mut result, arg3);
    add_if_some(&mut result, arg4);
    add_if_some(&mut result, arg5);
    add_if_some(&mut result, arg6);
    add_if_some(&mut result, arg7);
    add_if_some(&mut result, arg8);
    add_if_some(&mut result, arg9);

    result
}

fn add_if_some(vec: &mut Vec<String>, option: Option<String>) {
    if let Some(x) = option {
        vec.push(x);
    }
}

pub async fn find_character(
    data: &Data,
    guild_id: u64,
    character_name: &str,
) -> Result<CharacterCacheItem, ParseError> {
    match parse_user_input_to_character(data, guild_id, character_name).await {
        Some(character) => Ok(character),
        None => Err(ParseError::new(format!(
            "Unable to find a character named {}",
            character_name
        ))),
    }
}

pub async fn parse_user_input_to_character(
    data: &Data,
    guild_id: u64,
    text: &str,
) -> Option<CharacterCacheItem> {
    let characters = data.cache.get_characters().await;
    for (_, cache_item) in characters.iter() {
        if cache_item.guild_id == guild_id && text == cache_item.get_autocomplete_name() {
            return Some(cache_item.clone());
        }
    }

    // User didn't use an autocomplete name :<
    let lowercase_input = text.to_lowercase();
    let name_matches: Vec<&CharacterCacheItem> = characters
        .iter()
        .filter(|(_, cache_item)| {
            cache_item.guild_id == guild_id && cache_item.name.to_lowercase() == lowercase_input
        })
        .map(|(_, cache_item)| cache_item)
        .collect();

    if name_matches.len() != 1 {
        None
    } else {
        name_matches.first().cloned().cloned()
    }
}

async fn parse_character_names<'a>(
    ctx: &PoiseContext<'a>,
    guild_id: u64,
    names: &Vec<String>,
) -> Result<Vec<CharacterCacheItem>, String> {
    let mut result: Vec<CharacterCacheItem> = Vec::new();

    for x in names {
        if let Some(character) = parse_user_input_to_character(ctx.data(), guild_id, x).await {
            result.push(character);
        } else {
            return Err(format!("Unable to find a character named {}", x));
        }
    }

    let mut ids = Vec::new();
    for x in &result {
        if ids.contains(&x.id) {
            return Err(format!(
                "Duplicate character: {}",
                x.get_autocomplete_name()
            ));
        }

        ids.push(x.id);
    }

    Ok(result)
}

pub async fn find_wallet(
    data: &Data,
    guild_id: u64,
    wallet_name: &str,
) -> Result<WalletCacheItem, ParseError> {
    match parse_user_input_to_wallet(data, guild_id as i64, wallet_name).await {
        Some(wallet) => Ok(wallet),
        None => Err(ParseError::new(format!(
            "Unable to find a wallet named {}",
            wallet_name
        ))),
    }
}

pub async fn parse_user_input_to_wallet(
    data: &Data,
    guild_id: i64,
    text: &str,
) -> Option<WalletCacheItem> {
    let entries = sqlx::query!(
        "SELECT name, id FROM wallet WHERE wallet.guild_id = ?",
        guild_id
    )
    .fetch_all(&data.database)
    .await;

    if let Ok(entries) = entries {
        let lowercase_input = text.to_lowercase();
        let name_matches: Vec<WalletCacheItem> = entries
            .iter()
            .filter(|x| x.name.to_lowercase() == lowercase_input)
            .map(|x| WalletCacheItem {
                id: x.id,
                name: x.name.clone(),
                guild_id: guild_id as u64,
            })
            .collect();

        if name_matches.len() != 1 {
            None
        } else {
            name_matches.first().cloned()
        }
    } else {
        None
    }
}

const MISSING_GUILD_SETUP_ERROR_RESPONSE: &str =
    "Guild has not been set up! Please use `/setup_guild` first.";

/// Ensures that a guild with the specified guild_id exists.
/// If none is found, a new one is created.
async fn ensure_guild_exists<'a>(ctx: &PoiseContext<'a>, guild_id: i64) -> Result<(), Error> {
    let result = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_optional(&ctx.data().database)
    .await;

    let Ok(record) = result else {
        return Err("Error whilst checking whether guild exists!".into());
    };

    if record.is_some() {
        return Ok(());
    }

    persistence::create_guild(&ctx.data().database, guild_id).await
}

async fn get_guild_default_currency<'a>(
    ctx: &PoiseContext<'a>,
    guild_id: i64,
) -> Result<DefaultCurrency, Error> {
    let default_currency_id = sqlx::query!(
        "SELECT default_currency_id FROM guild WHERE id = ?",
        guild_id
    )
    .fetch_one(&ctx.data().database)
    .await?
    .default_currency_id;

    let Some(default_currency_id) = default_currency_id else {
        return Err(Error::from(MISSING_GUILD_SETUP_ERROR_RESPONSE.to_string()));
    };

    let currency = sqlx::query!(
        "SELECT emoji FROM currency WHERE id = ?",
        default_currency_id
    )
    .fetch_one(&ctx.data().database)
    .await?;

    Ok(DefaultCurrency {
        id: default_currency_id,
        emoji: currency.emoji,
    })
}

struct DefaultCurrency {
    pub id: i64,
    pub emoji: String,
}

async fn ensure_user_exists<'a>(ctx: &PoiseContext<'a>, user_id: i64, guild_id: i64) {
    let _ = sqlx::query!("INSERT OR IGNORE INTO user (id) VALUES (?)", user_id)
        .execute(&ctx.data().database)
        .await;

    let user = UserId::from(user_id as u64).to_user(ctx).await;
    if let Ok(user) = user {
        match sqlx::query!(
            "INSERT OR IGNORE INTO user_in_guild (user_id, guild_id) VALUES (?, ?)",
            user_id,
            guild_id,
        )
        .execute(&ctx.data().database)
        .await
        {
            Ok(result) => {
                if result.rows_affected() > 0 {
                    let nickname = user
                        .nick_in(ctx, GuildId::from(guild_id as u64))
                        .await
                        .unwrap_or(user.name.clone());

                    ctx.data()
                        .cache
                        .update_or_add_user_name(
                            &GuildId::from(guild_id as u64),
                            &UserId::from(user_id as u64),
                            nickname,
                            &ctx.data().database,
                        )
                        .await;
                }
            }
            Err(_) => todo!(),
        };
    }
}

pub struct BuildUpdatedStatMessageStringResult {
    pub message: String,
    pub components: Vec<CreateActionRow>,
    pub name: String,
    pub stat_channel_id: i64,
    pub stat_message_id: i64,
}

pub async fn ensure_character_has_currency(
    transaction: &mut SqliteTransaction<'_>,
    character: &CharacterCacheItem,
    currency: &CurrencyEntity,
    required_amount: i64,
    verb: &str,
) -> Result<i64, ValidationError> {
    let owned_amount =
        persistence::get_currency_character_amount(transaction, currency.id, character.id).await?;
    ensure_currency_record_has_at_least(
        &character.name,
        currency,
        required_amount,
        verb,
        owned_amount,
    )
}

pub async fn ensure_wallet_has_currency(
    transaction: &mut SqliteTransaction<'_>,
    wallet: &WalletCacheItem,
    currency: &CurrencyEntity,
    required_amount: i64,
    verb: &str,
) -> Result<i64, ValidationError> {
    let owned_amount =
        persistence::get_currency_wallet_amount(transaction, currency.id, wallet.id).await?;

    ensure_currency_record_has_at_least(&wallet.name, currency, required_amount, verb, owned_amount)
}

fn ensure_currency_record_has_at_least(
    entity_name: &str,
    currency: &CurrencyEntity,
    required_amount: i64,
    verb: &str,
    owned_amount: i64,
) -> Result<i64, ValidationError> {
    if owned_amount >= required_amount {
        Ok(owned_amount)
    } else {
        Err(ValidationError::new(format!(
            "**Unable to {} {} {}.**\n*{} only owns {} {}.*",
            verb, required_amount, currency.emoji, entity_name, owned_amount, currency.emoji,
        )))
    }
}

pub fn ensure_user_owns_character(
    user: &User,
    character: &CharacterCacheItem,
) -> Result<(), ValidationError> {
    if character.user_id == user.id.get() {
        Ok(())
    } else {
        Err(ValidationError::new(format!(
            "You don't seem to own a character named {} on this server.",
            character.name
        )))
    }
}

// TODO: Technically this should be persisted in the database and configurable on a per-server basis, but... as long as only one server uses the bot, who cares...? :D
const ADMIN_ROLE_ID: u64 = 1113123557292134480;
const GM_ROLE_ID: u64 = 1114261188323319878;
const TRIAL_GM_ROLE_ID: u64 = 1119538793310068787;

pub fn is_user_admin_or_gm(user_member: Cow<'_, Member>) -> bool {
    user_member
        .roles
        .iter()
        .any(|r| r.get() == ADMIN_ROLE_ID || r.get() == GM_ROLE_ID || r.get() == TRIAL_GM_ROLE_ID)
}

pub async fn ensure_user_owns_wallet_or_is_gm(
    data: &Data,
    user_id: i64,
    user_member: Cow<'_, Member>,
    wallet: &WalletCacheItem,
) -> Result<(), ValidationError> {
    if is_user_admin_or_gm(user_member) {
        return Ok(());
    }

    let owners = sqlx::query!(
        "SELECT * FROM character WHERE user_id = ? and id in (\
                SELECT character_id FROM wallet_owner WHERE wallet_id = ?)",
        user_id,
        wallet.id
    )
    .fetch_all(&data.database)
    .await;

    if let Ok(owners) = owners {
        if owners.is_empty() {
            Err(ValidationError::new(
                "Only wallet owners, GMs and Admins can withdraw money from wallet wallets.",
            ))
        } else {
            Ok(())
        }
    } else {
        Err(ValidationError::new(
            "Was unable to validate whether you are allowed to access this wallet. Please try again.",
        ))
    }
}

pub(crate) async fn handle_error_during_message_edit<'a>(
    ctx: &PoiseContext<'a>,
    e: serenity::Error,
    message_to_edit: Message,
    updated_message_content: impl Into<String>,
    components: Option<Vec<CreateActionRow>>,
    name: impl Into<String>,
) {
    error_handling::handle_error_during_message_edit(
        ctx.serenity_context(),
        e,
        message_to_edit,
        updated_message_content,
        components,
        name,
        Some(ctx.channel_id()),
    )
    .await;
}

async fn pokemon_from_autocomplete_string<'a>(
    ctx: &PoiseContext<'a>,
    name: &String,
) -> Result<&'a Pokemon, ParseError> {
    let data = ctx.data();
    data.game
        .get_pokemon_by_name(
            ctx.author().id,
            ctx.guild().map(|x| x.id),
            &data.database,
            name,
        )
        .await
}

pub struct ServerData {
    id: i64,
    name: Option<String>,
}

async fn get_servers_this_user_is_active_in(
    ctx: &PoiseContext<'_>,
) -> Result<Vec<ServerData>, sqlx::Error> {
    let user_id = ctx.author().id.get() as i64;

    sqlx::query_as!(
        ServerData,
        "
SELECT guild.id as id, guild.name as name
FROM guild
JOIN user_in_guild
    ON guild.id = user_in_guild.guild_id
WHERE user_in_guild.user_id = ? and guild.name IS NOT NULL",
        user_id
    )
    .fetch_all(&ctx.data().database)
    .await
}

#[cfg(test)]
mod permission_tests {
    use crate::Error;
    use crate::shared::data::Data;
    use poise::Command;

    /// Discord only enforces `default_member_permissions` for slash commands,
    /// so a restricted command must never be invokable as a prefix command.
    fn assert_restricted_commands_are_slash_only(
        commands: &[Command<Data, Error>],
        parent_is_restricted: bool,
    ) {
        for command in commands {
            let is_restricted =
                parent_is_restricted || !command.default_member_permissions.is_empty();
            assert!(
                !is_restricted || command.prefix_action.is_none(),
                "/{} is restricted, but can be run as a prefix command",
                command.name
            );
            assert_restricted_commands_are_slash_only(&command.subcommands, is_restricted);
        }
    }

    #[test]
    fn restricted_commands_are_slash_only() {
        let mut commands = super::get_all_global_commands();
        commands.append(&mut super::coc_specific::get_coc_commands());

        assert_restricted_commands_are_slash_only(&commands, false);
    }
}
