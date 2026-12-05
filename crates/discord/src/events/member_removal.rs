//! Retires the characters of members who leave, and tells some servers about it.

use crate::action_log::LogActionArguments;
use crate::retirement::retire;
use backend::character::CharacterRef;
use backend::character::retirement::characters_of_user;
use pokerole_discord_bot::{Data, Error};
use serenity::all::{ChannelId, Context, CreateAllowedMentions, CreateMessage, GuildId, User};

const EXPLORERS_OF_THE_SEA: u64 = 1113123066059436093;
const DEVELOPMENT_SERVER: u64 = 1115690620342763645;

pub async fn handle_removal(
    ctx: &Context,
    data: &Data,
    guild_id: GuildId,
    user: &User,
) -> Result<(), Error> {
    let characters =
        characters_of_user(&data.database, user.id.get() as i64, guild_id.get() as i64).await;

    match &characters {
        Ok(characters) => {
            for character in characters {
                let log_arguments = LogActionArguments::triggered_by_bot(ctx, &data.database);
                if let Err(e) = retire(ctx, data, log_arguments, character, user.id).await {
                    log::warn!("Failed to retire a character of a leaving member: {e}");
                }
            }
        }
        Err(e) => log::warn!("Failed to load the characters of a leaving member: {e}"),
    }

    // TODO: This should be a configurable database setting instead of being hardcoded.
    let Some(channel_id) = notification_channel(guild_id) else {
        return Ok(());
    };
    let names = describe(characters.as_deref().ok());
    ChannelId::new(channel_id)
        .send_message(
            ctx,
            CreateMessage::new()
                .content(format!(
                    "{}/{user} ({names}) has left the server.",
                    user.name
                ))
                .allowed_mentions(CreateAllowedMentions::default().empty_users()),
        )
        .await?;
    Ok(())
}

fn notification_channel(guild_id: GuildId) -> Option<u64> {
    match guild_id.get() {
        EXPLORERS_OF_THE_SEA => Some(1113127675586941140),
        DEVELOPMENT_SERVER => Some(1120344272571486309),
        _ => None,
    }
}

/// `None` if the characters could not be loaded.
fn describe(characters: Option<&[CharacterRef]>) -> String {
    match characters {
        None => "failed to check database for matching character names...?".to_string(),
        Some([]) => "didn't find any characters for them in the database".to_string(),
        Some(characters) => characters
            .iter()
            .map(|character| character.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_listed_by_name() {
        let character = |id, name: &str| CharacterRef {
            id,
            name: name.to_string(),
        };

        assert_eq!(
            "Ash, Gary",
            describe(Some(&[character(1, "Ash"), character(2, "Gary")]))
        );
        assert!(describe(Some(&[])).starts_with("didn't find"));
        assert!(describe(None).starts_with("failed"));
    }
}
