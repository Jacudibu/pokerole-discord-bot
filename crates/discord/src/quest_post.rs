//! The post of a quest: its signup list and buttons.

use crate::interactions::quest::signup_buttons;
use backend::quest::participants::{self, Signup};
use backend::quest::{self, SelectionMechanism};
use pokerole_discord_bot::{Data, Error, get_character_emoji};
use serenity::all::{ChannelId, Context, CreateActionRow, EditMessage, MessageId};

const MAX_SIGNUP_DISPLAY_COUNT: usize = 18;

struct Entry {
    signup: Signup,
    /// Includes the trailing space, empty if there is none.
    emoji: String,
}

/// Content and buttons of the quest post.
pub async fn quest_post(
    ctx: &Context,
    data: &Data,
    quest_id: i64,
) -> Result<(String, Vec<CreateActionRow>), Error> {
    let settings = quest::settings(&data.database, quest_id).await?;
    let entries = load_entries(ctx, data, quest_id).await?;
    let (mut text, has_hidden_signups) = render_participants(
        &entries,
        settings.maximum_participants,
        settings.mechanism,
        true,
    );
    text.push_str(&format!(
        "\nParticipant Selection Method: **{:?}**\nMaximum Participants: **{}**",
        settings.mechanism, settings.maximum_participants,
    ));
    text.push_str("\n**Use the buttons below to sign up!**");

    Ok((text, signup_buttons(settings.mechanism, has_hidden_signups)))
}

/// All signups, without the length limit of the quest post.
pub async fn full_participant_list(
    ctx: &Context,
    data: &Data,
    quest_id: i64,
) -> Result<String, Error> {
    let settings = quest::settings(&data.database, quest_id).await?;
    let entries = load_entries(ctx, data, quest_id).await?;
    let (text, _) = render_participants(
        &entries,
        settings.maximum_participants,
        settings.mechanism,
        false,
    );
    Ok(text)
}

pub async fn update_quest_message(ctx: &Context, data: &Data, quest_id: i64) -> Result<(), Error> {
    let settings = quest::settings(&data.database, quest_id).await?;
    let (text, buttons) = quest_post(ctx, data, quest_id).await?;

    let message = ctx
        .http
        .get_message(
            ChannelId::new(quest_id as u64),
            MessageId::new(settings.bot_message_id as u64),
        )
        .await;
    if let Ok(mut message) = message {
        message
            .edit(ctx, EditMessage::new().content(text).components(buttons))
            .await?;
    }
    Ok(())
}

async fn load_entries(ctx: &Context, data: &Data, quest_id: i64) -> Result<Vec<Entry>, Error> {
    let mut entries = Vec::new();
    for signup in participants::signups(&data.database, quest_id).await? {
        let emoji = match get_character_emoji(ctx, data, signup.character_id).await {
            Some(emoji) => format!("{emoji} "),
            None => String::new(),
        };
        entries.push(Entry { signup, emoji });
    }
    Ok(entries)
}

/// Returns the list, and whether signups were left out of it.
fn render_participants(
    entries: &[Entry],
    maximum_participants: i64,
    mechanism: SelectionMechanism,
    limit_length: bool,
) -> (String, bool) {
    let (mut accepted, mut waiting): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|x| x.signup.accepted);
    let mut text = String::new();
    if entries.is_empty() {
        return (text, false);
    }

    let (shown_accepted, shown_waiting) = if limit_length {
        (
            MAX_SIGNUP_DISPLAY_COUNT,
            MAX_SIGNUP_DISPLAY_COUNT - accepted.len().min(MAX_SIGNUP_DISPLAY_COUNT),
        )
    } else {
        (usize::MAX, usize::MAX)
    };
    let hidden_count = entries.len().saturating_sub(MAX_SIGNUP_DISPLAY_COUNT);

    if mechanism == SelectionMechanism::FirstComeFirstServe {
        // Manually added characters are accepted already, and take up spots too.
        let free_spots = (maximum_participants.max(0) as usize).saturating_sub(accepted.len());
        let count = waiting.len().min(free_spots);
        accepted.extend(waiting.drain(..count));
    }

    if mechanism != SelectionMechanism::FirstComeFirstServe && accepted.is_empty() {
        text.push_str("**Signups:**\n");
        add_names(&mut text, &waiting, shown_accepted, false);
    } else {
        text.push_str("**Participants:**\n");
        add_names(&mut text, &accepted, shown_accepted, true);
        if !waiting.is_empty() {
            text.push_str("\n**Waiting Queue:**\n");
            add_names(&mut text, &waiting, shown_waiting, false);
        }
    }

    if limit_length && hidden_count > 0 {
        text.push_str(&format!(
            "- **And {hidden_count} more!** Press the button below to see all.\n"
        ));
    }
    (text, hidden_count > 0)
}

fn add_names(text: &mut String, entries: &[&Entry], max: usize, link_character_sheet: bool) {
    for Entry { signup, emoji } in entries.iter().copied().take(max) {
        let link = if link_character_sheet {
            format!(" (<#{}>)", signup.stat_channel_id)
        } else {
            String::new()
        };
        text.push_str(&format!(
            "- {emoji}{} (<@{}>) Lv.{}{link}\n",
            signup.character_name,
            signup.user_id,
            1 + signup.character_experience / 100,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, accepted: bool) -> Entry {
        Entry {
            signup: Signup {
                character_id: id,
                character_name: format!("c{id}"),
                character_experience: 150,
                stat_channel_id: 7,
                user_id: 9,
                accepted,
            },
            emoji: String::new(),
        }
    }

    #[test]
    fn first_come_first_serve_fills_the_spots() {
        let entries = [entry(1, false), entry(2, false)];

        let (text, hidden) =
            render_participants(&entries, 1, SelectionMechanism::FirstComeFirstServe, true);

        assert_eq!(
            "**Participants:**\n- c1 (<@9>) Lv.2 (<#7>)\n\n**Waiting Queue:**\n- c2 (<@9>) Lv.2\n",
            text
        );
        assert!(!hidden);
    }

    #[test]
    fn manually_added_characters_take_up_spots() {
        let entries = [entry(1, true), entry(2, false), entry(3, false)];

        let (text, _) =
            render_participants(&entries, 2, SelectionMechanism::FirstComeFirstServe, true);

        let (participants, waiting) = text.split_once("**Waiting Queue:**").unwrap();
        assert!(participants.contains("c1 ") && participants.contains("c2 "));
        assert!(waiting.contains("c3 "));
    }

    #[test]
    fn more_manual_additions_than_spots_leave_everyone_else_waiting() {
        let entries = [entry(1, true), entry(2, true), entry(3, false)];

        let (text, _) =
            render_participants(&entries, 1, SelectionMechanism::FirstComeFirstServe, true);

        let (_, waiting) = text.split_once("**Waiting Queue:**").unwrap();
        assert!(waiting.contains("c3 "));
    }

    #[test]
    fn lists_signups_until_somebody_is_accepted() {
        let (text, _) =
            render_participants(&[entry(1, false)], 1, SelectionMechanism::Random, true);

        assert_eq!("**Signups:**\n- c1 (<@9>) Lv.2\n", text);
    }

    #[test]
    fn long_lists_are_cut_off_only_in_the_post() {
        let entries: Vec<Entry> = (0..20).map(|id| entry(id, false)).collect();

        let (post, hidden) = render_participants(&entries, 4, SelectionMechanism::GMPicks, true);
        let (full, _) = render_participants(&entries, 4, SelectionMechanism::GMPicks, false);

        assert!(hidden);
        assert!(post.contains("And 2 more!"));
        assert!(!post.contains("c18 "));
        assert!(full.contains("c19 "));
    }
}
