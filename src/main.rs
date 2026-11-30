mod backend;
mod commands;
mod database_mocks;
mod events;
mod shared;

use crate::shared::constants;
use env_logger::Builder;
use log::LevelFilter;
use poise::builtins::on_error;
use poise::{CreateReply, FrameworkError, serenity_prelude as serenity};
use serenity::all::GuildId;
use shared::data::Data;
use shared::errors::CommandInvocationError;
use shared::game_data;
use sqlx::{Pool, Sqlite};
use std::str::FromStr;
use std::sync::Arc;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() {
    init_logging();

    let data = Data::new(
        initialize_database().await,
        Arc::new(game_data::parser::multi_source_parser::parse_data().await),
    )
    .await;

    let global_commands = commands::get_all_global_commands();
    let coc_commands = commands::coc_specific::get_coc_commands();

    let mut all_commands = commands::get_all_global_commands();
    all_commands.append(&mut commands::coc_specific::get_coc_commands());

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: all_commands,
            // Mentions are a prefix by default, and prefix commands ignore `default_member_permissions`.
            prefix_options: poise::PrefixFrameworkOptions {
                prefix: None,
                dynamic_prefix: None,
                mention_as_prefix: false,
                ..Default::default()
            },
            event_handler: |framework_context, full_event| {
                Box::pin(events::handle_events(full_event, framework_context))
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
                    GuildId::from(constants::COC_SERVER_ID),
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

async fn handle_error(error: FrameworkError<'_, Data, Error>) {
    match error {
        FrameworkError::Command { ctx, error, .. } => {
            let should_error_get_logged = match error.downcast_ref::<CommandInvocationError>() {
                None => true,
                Some(e) => e.log,
            };

            if should_error_get_logged {
                log::error!(
                    "An error occurred in command /{}: {}",
                    &ctx.command().name,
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

async fn initialize_database() -> Pool<Sqlite> {
    let database = get_db_pool().await;

    sqlx::migrate!("./migrations")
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

pub fn init_logging() {
    Builder::new()
        .format_module_path(true)
        .filter(None, LevelFilter::Warn)
        .filter_module("pokerole_discord_bot", LevelFilter::max())
        .init();
}
