use crate::data::Data;
use crate::emoji::get_any_pokemon_emoji_with_space;
use crate::error_handling::log_error;
use crate::game_data_lookup::GameDataLookup;
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::character::player_info::{self, PlayerCharacter, PlayerInfo};
use backend::errors::{DatabaseError, ValidationError};
use game_data::parser::custom_data::PokemonSpeciesId;
use serenity::all::{ChannelId, Member, User};
use tokio::join;

/// Display Stats for a player
#[poise::command(slash_command, guild_only)]
pub async fn player_info(
    ctx: PoiseContext<'_>,
    #[description = "Which player?"] player: User,
) -> Result<(), Error> {
    let user_id = player.id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only");

    let user_in_guild = guild_id.member(&ctx, player.id);
    let info = player_info::load_player_info(&ctx.data().database, guild_id.get() as i64, user_id);
    let (user_in_guild, info) = join!(user_in_guild, info);

    let Ok(user_in_guild) = user_in_guild else {
        return Err(ValidationError::new(format!(
            "{} is not a member of this server.",
            player.display_name()
        ))
        .into());
    };
    let info = info.map_err(|e| {
        DatabaseError::new(format!(
            "Encountered an error when searching for characters for user {}: {}",
            user_in_guild, e
        ))
        .should_be_logged()
    })?;

    let character_list = build_character_list(
        ctx.serenity_context(),
        ctx.data(),
        &user_in_guild,
        &info.characters,
    )
    .await;
    let joined_at = match user_in_guild.joined_at {
        Some(date) => date.format("%c").to_string(),
        None => String::from("Unknown"),
    };
    let reply = render_player_info(
        user_in_guild.display_name(),
        &joined_at,
        &info,
        &character_list,
    );

    for message in split_long_messages(reply) {
        let _ = ctx.reply(message).await;
    }

    Ok(())
}

/// Characters whose species can't be resolved are logged and left out.
async fn build_character_list(
    ctx: &serenity::all::Context,
    data: &Data,
    user_in_guild: &Member,
    characters: &[PlayerCharacter],
) -> String {
    let mut result = String::new();
    for character in characters {
        let species_id = PokemonSpeciesId(character.species_id as u16);
        let Some(pokemon) = data
            .game
            .get(
                user_in_guild.guild_id.into(),
                user_in_guild.user.id,
                &data.database,
            )
            .await
            .pokemon_by_database_id
            .get(&species_id)
        else {
            log_error(ctx, format!(
                "Database values should always be valid, but couldn't find an API entry for character with id {:?} and poke_api id {:?}",
                user_in_guild.user.id,
                species_id
            )).await;

            continue;
        };
        let emoji = get_any_pokemon_emoji_with_space(ctx, &data.database, pokemon).await;
        result.push_str(&render_character(&emoji, character));
    }

    result
}

fn render_character(emoji: &str, character: &PlayerCharacter) -> String {
    let channel_id = ChannelId::new(character.stat_channel_id as u64);
    format!(
        "### {}{} – <#{}>\n        Level: {} ({} exp)\n",
        emoji, character.name, channel_id, character.level, character.experience
    )
}

fn render_player_info(
    display_name: &str,
    joined_at: &str,
    info: &PlayerInfo,
    character_list: &str,
) -> String {
    let hosted_quest_count = match info.hosted_quest_count {
        Some(count) => format!("\n**Hosted Quests:** {count}"),
        None => String::new(),
    };
    let gm_experience = match info.gm_experience {
        Some(experience) => format!("\n**GM Experience**: {experience}"),
        None => String::new(),
    };

    format!(
        "## {}
**Joined at**: {}
**Total Character Level**: {} 
**Total Experience**: {}
**Character Slots**: {}/{}{}{}
{}",
        display_name,
        joined_at,
        info.total_level,
        info.total_experience,
        info.characters.len(),
        info.character_slots,
        hosted_quest_count,
        gm_experience,
        character_list
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character() -> PlayerCharacter {
        PlayerCharacter {
            name: "Ash".into(),
            species_id: 25,
            level: 5,
            experience: 50,
            stat_channel_id: 200,
        }
    }

    #[test]
    fn renders_character() {
        assert_eq!(
            "### Ash – <#200>\n        Level: 5 (50 exp)\n",
            render_character("", &character())
        );
    }

    #[test]
    fn renders_player_info_without_unknown_values() {
        let info = PlayerInfo {
            characters: vec![character()],
            total_level: 5,
            total_experience: 450,
            character_slots: 2,
            hosted_quest_count: Some(1),
            gm_experience: None,
        };

        assert_eq!(
            "## Red\n**Joined at**: Unknown\n**Total Character Level**: 5 \n**Total Experience**: 450\n**Character Slots**: 1/2\n**Hosted Quests:** 1\nlist",
            render_player_info("Red", "Unknown", &info, "list")
        );
    }
}
