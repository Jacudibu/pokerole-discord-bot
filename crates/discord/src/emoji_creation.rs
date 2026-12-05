//! Uploading Pokémon emojis to a server.
//! Used by `/create_emojis` and by character creation and editing.

use crate::emoji::{self, EmojiData};
use crate::lookups::{ensure_guild_exists, send_error};
use backend::emoji::{EmojiKey, emoji_exists, store_emoji};
use game_data::enums::Gender;
use game_data::pokemon::Pokemon;
use log::{info, warn};
use poise::CreateReply;
use pokerole_discord_bot::PoiseContext;
use serenity::all::{CreateAttachment, Emoji, GuildId};

async fn upload_emoji_to_guild<'a>(
    ctx: &PoiseContext<'a>,
    emoji_data: EmojiData,
) -> Result<(GuildId, Emoji), Box<serenity::all::Error>> {
    let guild_id = ctx.guild_id().expect("create_emoji Command is guild_only!");
    let attachment = CreateAttachment::bytes(emoji_data.data, &emoji_data.name);
    match guild_id
        .create_emoji(&ctx, emoji_data.name.as_str(), &attachment.to_base64())
        .await
    {
        Ok(emoji) => {
            let _ = ctx
                .send(
                    CreateReply::default()
                        .content(format!("Created new emoji: {emoji}"))
                        .ephemeral(true),
                )
                .await;
            Ok((guild_id, emoji))
        }
        Err(e) => {
            // Server is probably at emoji capacity. Too bad!
            Err(Box::new(e))
        }
    }
}

pub async fn create_emojis_for_pokemon<'a>(
    ctx: &PoiseContext<'a>,
    pokemon: &Pokemon,
    gender: &Gender,
    is_shiny: bool,
) -> u8 {
    if pokemon.is_custom {
        return 0;
    }

    let guild_id = ctx.guild_id().expect("Emoji creation is guild_only.").get() as i64;
    let mut created_emojis = 0u8;
    if !emoji_exists_in_database(ctx, guild_id, pokemon, gender, is_shiny, false).await {
        create_emoji_and_notify_user(ctx, pokemon, gender, is_shiny, false).await;
        created_emojis += 1u8;
    }

    if pokemon.has_animated_sprite()
        && !emoji_exists_in_database(ctx, guild_id, pokemon, gender, is_shiny, true).await
    {
        create_emoji_and_notify_user(ctx, pokemon, gender, is_shiny, true).await;
        created_emojis += 1u8;
    }

    created_emojis
}

/// Treats Pokémon without species data and database errors as "does not exist".
async fn emoji_exists_in_database(
    ctx: &PoiseContext<'_>,
    guild_id: i64,
    pokemon: &Pokemon,
    gender: &Gender,
    is_shiny: bool,
    is_animated: bool,
) -> bool {
    let Some(key) = EmojiKey::new(guild_id, pokemon, *gender, is_shiny, is_animated) else {
        return false;
    };
    emoji_exists(&ctx.data().database, key)
        .await
        .unwrap_or(false)
}

async fn create_emoji_and_notify_user<'a>(
    ctx: &PoiseContext<'a>,
    pokemon: &Pokemon,
    gender: &Gender,
    is_shiny: bool,
    is_animated: bool,
) {
    let guild_id = ctx.guild_id().expect("Creating emoji is guild_only!").get() as i64;
    if let Err(e) = ensure_guild_exists(ctx, guild_id).await {
        let _ = send_error(ctx, &e.to_string()).await;
        return;
    }

    match emoji::get_emoji_data(pokemon, gender, is_shiny, is_animated) {
        Ok(emoji_data) => match upload_emoji_to_guild(ctx, emoji_data).await {
            Ok((guild_id, emoji)) => {
                let Some(key) = EmojiKey::new(
                    guild_id.get() as i64,
                    pokemon,
                    *gender,
                    is_shiny,
                    is_animated,
                ) else {
                    warn!("Created an emoji for a Pokémon without species data (so no pokeApi)");
                    return;
                };
                if let Err(e) = store_emoji(&ctx.data().database, key, &emoji.to_string()).await {
                    info!("{e:?}");
                }
            }
            Err(e) => {
                let _ = send_error(
                    ctx,
                    &format!(
                        "Something went wrong when uploading the emoji to discord: {:?}",
                        e
                    ),
                )
                .await;
            }
        },
        Err(e) => {
            let _ = send_error(
                ctx,
                &format!("Something went wrong when parsing the emoji: {:?}", e),
            )
            .await;
        }
    }
}
