//! The buttons below a quest post, and the "quest history" button on character posts.
//!
//! The custom ids must stay stable, as buttons on old posts keep using them.

use crate::Error;
use crate::button_building::create_button;
use crate::data::Data;
use crate::message_splitting::split_long_messages;
use crate::quest_post::{full_participant_list, update_quest_message};
use backend::errors::CommandInvocationError;
use backend::quest::SelectionMechanism;
use backend::quest::history;
use backend::quest::random_selection::{self, ChosenParticipant, SelectionError};
use backend::quest::signup::{self, AvailableCharacter, SignUpError};
use chrono::Utc;
use rand::SeedableRng;
use rand::rngs::StdRng;
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateButton, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage,
};

const SIGN_UP: &str = "quest-sign-up";
const SIGN_OUT: &str = "quest-sign-out";
const SELECT_RANDOM: &str = "quest-add-random-participants";
const LIST_ALL: &str = "quest-list-all-participants";
const HISTORY: &str = "quest-history";

/// How long a click on a character button keeps the queue position of the first click.
const QUEUE_POSITION_SECONDS: i64 = 60;

/// The buttons of a quest post.
pub fn signup_buttons(
    mechanism: SelectionMechanism,
    has_hidden_signups: bool,
) -> Vec<CreateActionRow> {
    let button = |label, custom_id, style| create_button(label, custom_id, false).style(style);
    let mut buttons = vec![
        button("Sign up!", SIGN_UP, ButtonStyle::Success),
        button("Sign out", SIGN_OUT, ButtonStyle::Danger),
    ];
    if mechanism == SelectionMechanism::Random {
        buttons.push(button(
            "Select Random Participants",
            SELECT_RANDOM,
            ButtonStyle::Secondary,
        ));
    }

    let mut rows = vec![CreateActionRow::Buttons(buttons)];
    if has_hidden_signups {
        rows.push(CreateActionRow::Buttons(vec![button(
            "Show all participants!",
            LIST_ALL,
            ButtonStyle::Primary,
        )]));
    }
    rows
}

pub fn is_quest_button(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && [SIGN_UP, SIGN_OUT, SELECT_RANDOM, LIST_ALL, HISTORY]
            .contains(&command(&interaction.data.custom_id))
}

fn command(custom_id: &str) -> &str {
    custom_id.split('_').next().unwrap_or_default()
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    match command(&interaction.data.custom_id) {
        SIGN_UP => sign_up(ctx, interaction, data).await,
        SIGN_OUT => sign_out(ctx, interaction, data).await,
        SELECT_RANDOM => select_random(ctx, interaction, data).await,
        LIST_ALL => list_all(ctx, interaction, data).await,
        HISTORY => show_history(ctx, interaction, data).await,
        _ => Ok(()),
    }
}

async fn sign_up(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let guild_id = guild_id(interaction);
    let user_id = interaction.user.id.get() as i64;
    let characters = signup::available_characters(&data.database, guild_id, user_id).await?;
    let now = Utc::now().timestamp();

    if let Some((character_id, first_click)) = parse_character_button(&interaction.data.custom_id)?
    {
        if characters.iter().all(|x| x.id != character_id) {
            // The character got retired since the buttons were sent. The buttons are only shown to
            // their owner, so anything else means someone crafted the click themselves.
            log::warn!(
                "User {user_id} tried to sign up character {character_id}, which isn't available to them."
            );
            let message = CreateInteractionResponseMessage::new()
                .content("That character can't be signed up anymore. Did they retire?")
                .components(Vec::new());
            interaction
                .create_response(ctx, CreateInteractionResponse::UpdateMessage(message))
                .await?;
            return Ok(());
        }
        let response = CreateInteractionResponse::UpdateMessage;
        let timestamp = queue_timestamp(first_click, now);
        return persist_and_reply(ctx, interaction, data, character_id, timestamp, response).await;
    }

    if characters.is_empty() {
        return reply(
            ctx,
            interaction,
            CreateInteractionResponseMessage::new()
                .ephemeral(true)
                .content("You don't have any characters on this server which could sign up!"),
        )
        .await;
    }

    if let [character] = characters.as_slice() {
        let response = CreateInteractionResponse::Message;
        return persist_and_reply(ctx, interaction, data, character.id, now, response).await;
    }

    reply(
        ctx,
        interaction,
        CreateInteractionResponseMessage::new()
            .ephemeral(true)
            .content("Which character would you like to sign up?")
            .components(character_buttons(&characters, now)),
    )
    .await
}

async fn persist_and_reply(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
    character_id: i64,
    timestamp: i64,
    response: fn(CreateInteractionResponseMessage) -> CreateInteractionResponse,
) -> Result<(), Error> {
    let quest_id = interaction.channel_id.get() as i64;
    let result = signup::sign_up(&data.database, quest_id, character_id, timestamp).await;

    let message = CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .content(render_sign_up(result))
        .components(Vec::new());
    interaction.create_response(ctx, response(message)).await?;

    update_quest_message(ctx, data, quest_id).await
}

async fn sign_out(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let quest_id = interaction.channel_id.get() as i64;
    let user_id = interaction.user.id.get() as i64;
    let removed =
        signup::sign_out(&data.database, quest_id, guild_id(interaction), user_id).await?;

    let text = if removed > 0 {
        "Removed your signups!"
    } else {
        "Seems like you weren't signed up for this quest in the first place!"
    };
    reply(
        ctx,
        interaction,
        CreateInteractionResponseMessage::new()
            .ephemeral(true)
            .content(text)
            .components(Vec::new()),
    )
    .await?;

    if removed > 0 {
        update_quest_message(ctx, data, quest_id).await?;
    }
    Ok(())
}

async fn select_random(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let quest_id = interaction.channel_id.get() as i64;
    let user_id = interaction.user.id.get() as i64;
    // `rand::rng()` can't be held across an await point.
    let mut rng = StdRng::from_rng(&mut rand::rng());
    let result =
        random_selection::select_random_participants(&data.database, quest_id, user_id, &mut rng)
            .await;

    let was_error = result.is_err();
    let text = match result {
        Ok(chosen) => render_selection(&chosen),
        Err(e) => render_selection_error(e),
    };
    reply(
        ctx,
        interaction,
        CreateInteractionResponseMessage::new()
            .ephemeral(was_error)
            .content(text),
    )
    .await?;

    if !was_error {
        update_quest_message(ctx, data, quest_id).await?;
    }
    Ok(())
}

async fn list_all(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let quest_id = interaction.channel_id.get() as i64;
    let text = full_participant_list(ctx, data, quest_id).await?;

    // Could also add pagination when this gets too ridiculous
    reply_in_parts(ctx, interaction, text).await;
    Ok(())
}

async fn show_history(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let character_id = parse_history_button(&interaction.data.custom_id)?;
    let quest_ids = history::completed_quests(&data.database, character_id).await?;
    reply_in_parts(ctx, interaction, render_history(&quest_ids)).await;
    Ok(())
}

/// Sends a text of any length, visible only to the user who clicked.
async fn reply_in_parts(ctx: &Context, interaction: &ComponentInteraction, text: String) {
    // An interaction only takes one response, further parts have to be follow-ups.
    let mut first = true;
    for text in split_long_messages(text) {
        if first {
            let message = CreateInteractionResponseMessage::new()
                .ephemeral(true)
                .content(text);
            let _ = reply(ctx, interaction, message).await;
            first = false;
        } else {
            let followup = CreateInteractionResponseFollowup::new()
                .content(text)
                .ephemeral(true);
            let _ = interaction.create_followup(ctx, followup).await;
        }
    }
}

async fn reply(
    ctx: &Context,
    interaction: &ComponentInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<(), Error> {
    interaction
        .create_response(ctx, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}

fn guild_id(interaction: &ComponentInteraction) -> i64 {
    interaction
        .guild_id
        .expect("Command should be guild_only")
        .get() as i64
}

/// The character and the time of the first click, if this is the button of a specific character.
fn parse_character_button(custom_id: &str) -> Result<Option<(i64, i64)>, std::num::ParseIntError> {
    let mut parts = custom_id.split('_').skip(1);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(character_id), Some(timestamp), None) => {
            Ok(Some((character_id.parse()?, timestamp.parse()?)))
        }
        _ => Ok(None),
    }
}

fn parse_history_button(custom_id: &str) -> Result<i64, CommandInvocationError> {
    let argument = custom_id.split('_').nth(1).unwrap_or_default();
    argument.parse().map_err(|_| {
        CommandInvocationError::new(format!("Invalid character ID in request: {argument}"))
            .should_be_logged()
    })
}

fn render_history(quest_ids: &[i64]) -> String {
    if quest_ids.is_empty() {
        return "Seems like this character hasn't completed any quests yet!".into();
    }

    let mut result = String::from("### Quest History\n");
    for quest_id in quest_ids {
        result.push_str(&format!("<#{quest_id}>\n"));
    }
    result.push_str("\n(If any of these say 'Unknown', you need to tap on them to load the channel name. That's just how Discord works, sorry!)");
    result
}

fn queue_timestamp(first_click: i64, now: i64) -> i64 {
    if now - first_click > QUEUE_POSITION_SECONDS {
        now
    } else {
        first_click
    }
}

fn character_buttons(characters: &[AvailableCharacter], now: i64) -> Vec<CreateActionRow> {
    characters
        .iter()
        .map(|x| create_button(&x.name, &format!("{SIGN_UP}_{}_{now}", x.id), false))
        .collect::<Vec<CreateButton>>()
        .chunks(5)
        .map(|chunk| CreateActionRow::Buttons(chunk.to_vec()))
        .collect()
}

fn render_sign_up(result: Result<(), SignUpError>) -> String {
    match result {
        Ok(()) => String::from("Successfully signed up!"),
        Err(SignUpError::AlreadySignedUp) => String::from("Seems like you are already signed up!"),
        Err(SignUpError::Database(e)) => format!("**Something went wrong!**\n{e}"),
    }
}

fn render_selection(chosen: &[ChosenParticipant]) -> String {
    let mut result = String::from("The following participants were randomly chosen:\n");
    for participant in chosen {
        result.push_str(&format!(
            "- {} (<@{}>)\n",
            participant.character_name, participant.user_id
        ));
    }
    result
}

fn render_selection_error(error: SelectionError) -> String {
    match error {
        SelectionError::NotQuestOwner => "Only the quest owner can do this, sorry!".into(),
        SelectionError::QuestFull => "The quest is already full! If you want to add more participants, either add them manually or remove one of the already accepted players.".into(),
        SelectionError::NobodyWaiting => {
            "Doesn't seem like there are any participants waiting for a spot!".into()
        }
        SelectionError::Database(e) => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_character_buttons() {
        assert_eq!(Ok(None), parse_character_button("quest-sign-up"));
        assert_eq!(
            Ok(Some((5, 1000))),
            parse_character_button("quest-sign-up_5_1000")
        );
        assert!(parse_character_button("quest-sign-up_a_1000").is_err());
    }

    #[test]
    fn parses_history_buttons() {
        assert_eq!(5, parse_history_button("quest-history_5").unwrap());
        assert!(parse_history_button("quest-history").is_err());
        assert!(parse_history_button("quest-history_a").is_err());
    }

    #[test]
    fn renders_history() {
        assert!(render_history(&[7, 8]).starts_with("### Quest History\n<#7>\n<#8>\n\n("));
        assert!(render_history(&[]).contains("hasn't completed any quests yet"));
    }

    #[test]
    fn queue_position_expires() {
        assert_eq!(100, queue_timestamp(100, 160));
        assert_eq!(161, queue_timestamp(100, 161));
    }

    #[test]
    fn renders_selection() {
        let chosen = [ChosenParticipant {
            character_id: 1,
            character_name: "Ash".into(),
            user_id: 2,
        }];

        assert_eq!(
            "The following participants were randomly chosen:\n- Ash (<@2>)\n",
            render_selection(&chosen)
        );
    }
}
