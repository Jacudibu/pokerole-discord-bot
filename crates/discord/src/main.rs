mod action_log;
mod action_log_message;
mod autocompletion;
mod button_building;
mod character_post;
mod character_stats;
mod choices;
mod commands;
mod dice_rolls;
mod emoji;
mod emoji_creation;
mod error_handling;
mod error_log;
mod events;
mod game_data_lookup;
mod input_validation;
mod interactions;
mod level_up;
mod lookups;
mod persistence;
mod pokemon_types;
mod purchase_flow;
mod quest_post;
mod retirement;
mod role_permissions;

use commands::{
    ability, about, add_quest_participant, add_wallet_owner, admin_intervention, area_attack_roll,
    attack_roll, boon, calculate_hp_damage_modifier, character_sheet, complete_quest,
    create_character, create_character_post, create_emojis, create_quest,
    create_role_reaction_post, create_wallet, edit_character, edit_guild, edit_rules, edit_wallet,
    efficiency, encounter, give_currency, item, learns, metronome, nature, pay, pin_or_unpin,
    player_info, poke_move, potion, remove_quest_participant, reset_character_stats,
    retire_character, reward_currency, reward_experience, reward_giving_combat_tutorial,
    reward_giving_tour, reward_money, reward_spar, reward_terastallization, roll, rule, say, scale,
    select_random, server_stats, setting_time_offset, stats, status, store_gm_experience,
    successive_action_roll, timestamp, unlock_hidden_ability, unretire_character, upgrade_backpack,
    use_gm_experience, use_terastallization, wallet_info, weather, withdraw,
};
use env_logger::Builder;
use error_log::should_be_logged;
use game_data::parser::multi_source_parser::DataPaths;
use game_data::parser::multi_source_parser::parse_data;
use log::LevelFilter;
use poise::builtins::on_error;
use poise::{Command, CreateReply, FrameworkError, serenity_prelude as serenity};
use pokerole_discord_bot::{COC_SERVER_ID, Data, Error};
use serenity::all::GuildId;
use sqlx::{Pool, Sqlite};
use std::str::FromStr;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    init_logging();

    let data = Data::new(
        initialize_database().await,
        Arc::new(parse_data(&data_paths_from_env()).await),
    )
    .await;

    let global_commands = get_global_commands();
    let coc_commands = get_coc_commands();

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: get_all_commands(),
            // Mentions are a prefix by default, and prefix commands ignore `default_member_permissions`.
            prefix_options: poise::PrefixFrameworkOptions {
                prefix: None,
                dynamic_prefix: None,
                mention_as_prefix: false,
                ..Default::default()
            },
            event_handler: |framework_context, full_event| {
                Box::pin(interactions::handle_events(full_event, framework_context))
            },
            on_error: |error| Box::pin(handle_error(error)),
            ..Default::default()
        })
        .setup(|ctx, _ready, _framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &global_commands)
                    .await
                    .map_err(|e| format!("Failed to register global commands: {}", e))?;

                if let Err(e) = poise::builtins::register_in_guild(
                    ctx,
                    &coc_commands,
                    GuildId::from(COC_SERVER_ID),
                )
                .await
                {
                    log::error!("Failed to register COC commands: {}", e);
                }

                Ok(data)
            })
        })
        .build();

    let token = std::env::var("DISCORD_TOKEN").expect("missing DISCORD_TOKEN");
    let intents =
        serenity::GatewayIntents::non_privileged().union(serenity::GatewayIntents::GUILD_MEMBERS);

    let client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await;
    client
        .expect("Creating client failed!")
        .start()
        .await
        .unwrap();
}

/// Commands of the old code, plus the ones which have been moved into this crate.
fn get_global_commands() -> Vec<Command<Data, Error>> {
    let mut commands = pokerole_discord_bot::get_all_global_commands();
    commands.push(about::about());
    commands.push(edit_character::edit_character());
    commands.push(create_character::create_character());
    commands.push(create_character::initialize_character());
    commands.push(unlock_hidden_ability::unlock_hidden_ability());
    commands.push(upgrade_backpack::upgrade_backpack());
    commands.push(reset_character_stats::reset_character_stats());
    commands.push(unretire_character::unretire_character());
    commands.push(character_sheet::character_sheet());
    commands.push(create_character_post::create_character_post());
    commands.push(create_emojis::create_emojis());
    commands.push(edit_guild::edit_guild());
    commands.push(edit_rules::edit_rules());
    commands.push(encounter::encounter());
    commands.push(rule::rule());
    commands.push(status::status());
    commands.push(potion::potion());
    commands.push(nature::nature());
    commands.push(item::item());
    commands.push(ability::ability());
    commands.push(admin_intervention::admin_intervention());
    commands.push(area_attack_roll::area_attack_roll());
    commands.push(add_quest_participant::add_quest_participant());
    commands.push(complete_quest::complete_quest());
    commands.push(create_quest::create_quest());
    commands.push(create_role_reaction_post::create_role_reaction_post());
    commands.push(remove_quest_participant::remove_quest_participant());
    commands.push(retire_character::retire_character());
    commands.push(attack_roll::attack_roll());
    commands.push(calculate_hp_damage_modifier::calculate_hp_damage_modifier());
    commands.push(efficiency::efficiency());
    commands.push(give_currency::give_currency());
    commands.push(learns::learns());
    commands.push(metronome::metronome());
    commands.push(poke_move::poke_move());
    commands.push(stats::stats());
    commands.push(stats::pokemon());
    commands.push(pay::pay());
    commands.push(pin_or_unpin::pin_or_unpin());
    commands.push(player_info::player_info());
    commands.push(reward_currency::reward_currency());
    commands.push(reward_experience::reward_experience());
    commands.push(reward_giving_combat_tutorial::reward_giving_combat_tutorial());
    commands.push(reward_giving_tour::reward_giving_tour());
    commands.push(reward_money::reward_money());
    commands.push(reward_spar::reward_spar());
    commands.push(reward_terastallization::reward_terastallization());
    commands.push(roll::r());
    commands.push(roll::roll());
    commands.push(say::say());
    commands.push(scale::scale());
    commands.push(select_random::select_random());
    commands.push(server_stats::server_stats());
    commands.push(setting_time_offset::setting_time_offset());
    commands.push(timestamp::timestamp());
    commands.push(successive_action_roll::successive_action_roll());
    commands.push(store_gm_experience::store_gm_experience());
    commands.push(use_gm_experience::use_gm_experience());
    commands.push(use_terastallization::use_terastallization());
    commands.push(weather::weather());
    commands.push(withdraw::withdraw());
    commands.push(create_wallet::create_wallet());
    commands.push(add_wallet_owner::add_wallet_owner());
    commands.push(edit_wallet::edit_wallet());
    commands.push(wallet_info::wallet_info());
    commands
}

/// Commands which are only registered on the CoC server.
fn get_coc_commands() -> Vec<Command<Data, Error>> {
    vec![boon::boon()]
}

fn get_all_commands() -> Vec<Command<Data, Error>> {
    let mut commands = get_global_commands();
    commands.append(&mut get_coc_commands());
    commands
}

async fn handle_error(error: FrameworkError<'_, Data, Error>) {
    match error {
        FrameworkError::Command { ctx, error, .. } => {
            if should_be_logged(&error) {
                log::error!(
                    "An error occurred in command /{}: {}",
                    ctx.command().name,
                    error
                );
            }
            if let Err(e) = ctx
                .send(
                    CreateReply::default()
                        .ephemeral(true)
                        .reply(true)
                        .content(error.to_string()),
                )
                .await
            {
                log::error!("Fatal error while sending error message: {}", e);
            }
        }
        _ => {
            if let Err(e) = on_error(error).await {
                log::error!("Fatal error while sending error message: {}", e);
            }
        }
    }
}

fn data_paths_from_env() -> DataPaths {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("missing {name}"));
    DataPaths {
        pokemon_api: var("POKEMON_API"),
        pokerole_data: var("POKEROLE_DATA").into(),
        custom_data: var("CUSTOM_DATA").into(),
    }
}

async fn initialize_database() -> Pool<Sqlite> {
    let database = get_db_pool().await;

    sqlx::migrate!("../../migrations")
        .run(&database)
        .await
        .expect("Couldn't run database migrations");

    database
}

async fn get_db_pool() -> Pool<Sqlite> {
    let url = std::env::var("DATABASE_URL").expect("missing DATABASE_URL");
    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::from_str(url.as_str())
                .expect("Unable to parse DATABASE_URL"),
        )
        .await
        .expect("Couldn't connect to database")
}

fn init_logging() {
    Builder::new()
        .format_module_path(true)
        .filter(None, LevelFilter::Warn)
        // Covers both this binary and the library of the same name.
        .filter_module("pokerole_discord_bot", LevelFilter::max())
        .filter_module("backend", LevelFilter::max())
        .filter_module("game_data", LevelFilter::max())
        .init();
}

#[cfg(test)]
mod permission_tests {
    use poise::Command;
    use pokerole_discord_bot::{Data, Error};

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
        assert_restricted_commands_are_slash_only(&super::get_all_commands(), false);
    }
}
