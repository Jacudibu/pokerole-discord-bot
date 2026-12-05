//! The post of a quest: its signup list and buttons.

use crate::Error;
use crate::data::Data;
use crate::emoji::get_character_emoji;
use crate::interactions::quest::signup_buttons;
use backend::quest::participants::{self, Signup};
use backend::quest::{self, SelectionMechanism};
use serenity::all::{ChannelId, Context, CreateActionRow, EditMessage, MessageId};

/// Discord rejects longer messages.
const MESSAGE_CHARACTER_LIMIT: usize = 2000;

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
    let mut footer = format!(
        "\nParticipant Selection Method: **{:?}**\nMaximum Participants: **{}**",
        settings.mechanism, settings.maximum_participants,
    );
    footer.push_str("\n**Use the buttons below to sign up!**");

    let budget = MESSAGE_CHARACTER_LIMIT - footer.chars().count();
    let (mut text, has_hidden_signups) = render_participants(
        &entries,
        settings.maximum_participants,
        settings.mechanism,
        Some(budget),
    );
    text.push_str(&footer);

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
        None,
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

/// Returns the list, and whether signups were left out of it to stay within `budget` characters.
fn render_participants(
    entries: &[Entry],
    maximum_participants: i64,
    mechanism: SelectionMechanism,
    budget: Option<usize>,
) -> (String, bool) {
    let (mut accepted, mut waiting): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|x| x.signup.accepted);
    if entries.is_empty() {
        return (String::new(), false);
    }

    if mechanism == SelectionMechanism::FirstComeFirstServe {
        // Manually added characters are accepted already, and take up spots too.
        let free_spots = (maximum_participants.max(0) as usize).saturating_sub(accepted.len());
        let count = waiting.len().min(free_spots);
        accepted.extend(waiting.drain(..count));
    }

    let lines: Vec<String> =
        if mechanism != SelectionMechanism::FirstComeFirstServe && accepted.is_empty() {
            section("**Signups:**\n", &waiting, false)
        } else {
            let mut lines = section("**Participants:**\n", &accepted, true);
            lines.extend(section("\n**Waiting Queue:**\n", &waiting, false));
            lines
        };

    let full: String = lines.concat();
    match budget {
        Some(budget) if full.chars().count() > budget => (cut_off(&lines, budget), true),
        _ => (full, false),
    }
}

/// One string per signup, the first one preceded by the heading.
fn section(heading: &str, entries: &[&Entry], link_character_sheet: bool) -> Vec<String> {
    entries
        .iter()
        .enumerate()
        .map(|(index, Entry { signup, emoji })| {
            let heading = if index == 0 { heading } else { "" };
            let link = if link_character_sheet {
                format!(" (<#{}>)", signup.stat_channel_id)
            } else {
                String::new()
            };
            format!(
                "{heading}- {emoji}{} (<@{}>) Lv.{}{link}\n",
                signup.character_name,
                signup.user_id,
                1 + signup.character_experience / 100,
            )
        })
        .collect()
}

/// As many whole lines as fit, followed by how many were left out.
fn cut_off(lines: &[String], budget: usize) -> String {
    let note = |hidden| format!("- **And {hidden} more!** Press the button below to see all.\n");
    // The final number is at most this long.
    let available = budget.saturating_sub(note(lines.len()).chars().count());

    let mut text = String::new();
    let mut length = 0;
    let mut shown = 0;
    for line in lines {
        length += line.chars().count();
        if length > available {
            break;
        }
        text.push_str(line);
        shown += 1;
    }
    text.push_str(&note(lines.len() - shown));
    text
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
            render_participants(&entries, 1, SelectionMechanism::FirstComeFirstServe, None);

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
            render_participants(&entries, 2, SelectionMechanism::FirstComeFirstServe, None);

        let (participants, waiting) = text.split_once("**Waiting Queue:**").unwrap();
        assert!(participants.contains("c1 ") && participants.contains("c2 "));
        assert!(waiting.contains("c3 "));
    }

    #[test]
    fn more_manual_additions_than_spots_leave_everyone_else_waiting() {
        let entries = [entry(1, true), entry(2, true), entry(3, false)];

        let (text, _) =
            render_participants(&entries, 1, SelectionMechanism::FirstComeFirstServe, None);

        let (_, waiting) = text.split_once("**Waiting Queue:**").unwrap();
        assert!(waiting.contains("c3 "));
    }

    #[test]
    fn lists_signups_until_somebody_is_accepted() {
        let (text, _) =
            render_participants(&[entry(1, false)], 1, SelectionMechanism::Random, None);

        assert_eq!("**Signups:**\n- c1 (<@9>) Lv.2\n", text);
    }

    #[test]
    fn long_lists_are_cut_off_only_in_the_post() {
        let entries: Vec<Entry> = (0..100).map(|id| entry(id, false)).collect();
        let mechanism = SelectionMechanism::FirstComeFirstServe;

        let (post, hidden) = render_participants(&entries, 8, mechanism, Some(500));
        let (full, full_hidden) = render_participants(&entries, 8, mechanism, None);

        assert!(hidden);
        assert!(post.chars().count() <= 500, "{post}");
        let shown = post.matches("(<@9>)").count();
        assert!(
            post.contains(&format!("And {} more!", 100 - shown)),
            "{post}"
        );
        assert!(!full_hidden);
        assert_eq!(100, full.matches("(<@9>)").count());
    }

    #[test]
    fn a_list_which_exactly_fits_is_not_cut_off() {
        let entries: Vec<Entry> = (0..30).map(|id| entry(id, false)).collect();
        let mechanism = SelectionMechanism::GMPicks;
        let (full, _) = render_participants(&entries, 4, mechanism, None);

        let (post, hidden) =
            render_participants(&entries, 4, mechanism, Some(full.chars().count()));

        assert!(!hidden);
        assert_eq!(full, post);
    }
}
