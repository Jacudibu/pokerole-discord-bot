//! Entry point for events and for button and select menu interactions.

pub mod dataset_select;
mod disable_button;
pub mod metronome;
pub mod pokemon_info;
pub mod quest;
pub mod roll_again;
pub mod stat_editor;
pub mod time_offset;
pub mod toggle_role;

use crate::Error;
use crate::data::Data;
use crate::error_log::{send_error_to_log_channel, should_be_logged};
use crate::events::{self, emoji_reaction, member_removal, members};
use crate::message_splitting::split_long_messages;
use serenity::all::{
    ComponentInteraction, Context, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, FullEvent, Interaction,
};

type FrameworkContext<'a> = poise::FrameworkContext<'a, Data, Error>;

pub async fn handle_events(
    event: &FullEvent,
    framework: FrameworkContext<'_>,
) -> Result<(), Error> {
    let ctx = framework.serenity_context;
    let data = framework.user_data;
    if let FullEvent::InteractionCreate {
        interaction: Interaction::Component(component),
    } = event
    {
        if let Err(error) = handle_component(framework, component).await {
            report_error(ctx, component, error).await;
        }
        return Ok(());
    }

    match event {
        FullEvent::Ready { .. } => events::on_ready(ctx, data).await,
        FullEvent::ReactionAdd { add_reaction } => {
            return emoji_reaction::handle_reaction_add(ctx, add_reaction).await;
        }
        FullEvent::GuildMemberAddition { new_member } => {
            return members::handle_addition(ctx, data, new_member).await;
        }
        FullEvent::GuildMemberUpdate { new: Some(new), .. } => {
            members::update_name(data, new).await
        }
        FullEvent::GuildMemberUpdate {
            old_if_available,
            new: None,
            event,
        } => {
            send_error_to_log_channel(
                ctx,
                format!(
                    "Encountered a weird edge case in GuildMemberUpdate.\n old: {old_if_available:?}\n new: None, event: {event:?}"
                ),
            )
            .await;
        }
        FullEvent::GuildMemberRemoval { guild_id, user, .. } => {
            return member_removal::handle_removal(ctx, data, *guild_id, user).await;
        }
        _ => {}
    }

    Ok(())
}

/// Buttons and select menus.
async fn handle_component(
    framework: FrameworkContext<'_>,
    component: &ComponentInteraction,
) -> Result<(), Error> {
    let ctx = framework.serenity_context;
    let data = framework.user_data;
    if roll_again::is_roll_again(component) {
        return roll_again::handle(ctx, component).await;
    }
    if time_offset::is_time_offset(component) {
        return time_offset::handle(ctx, component, data).await;
    }
    if toggle_role::is_toggle_role(component) {
        return toggle_role::handle(ctx, component, data).await;
    }
    if metronome::is_metronome(component) {
        return metronome::handle(ctx, component, data).await;
    }
    if pokemon_info::is_pokemon_info(component) {
        return pokemon_info::handle(ctx, component, data).await;
    }
    if dataset_select::is_dataset_select(component) {
        return dataset_select::handle(ctx, component, data).await;
    }
    if stat_editor::is_stat_editor(component) {
        return stat_editor::handle(framework, component).await;
    }
    if quest::is_quest_button(component) {
        return quest::handle(ctx, component, data).await;
    }
    Ok(())
}

/// Tells the user who clicked what went wrong, like a failed command does.
async fn report_error(ctx: &Context, component: &ComponentInteraction, error: Error) {
    let custom_id = &component.data.custom_id;
    if should_be_logged(&error) {
        log::error!("An error occurred in interaction '{custom_id}': {error}");
    }

    // Only the first part, in case the error is too long for a single message.
    let Some(content) = split_long_messages(error.to_string()).into_iter().next() else {
        return;
    };
    let message = CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .content(&content);
    let response = CreateInteractionResponse::Message(message);
    // Fails if the handler has already responded, for example by disabling the button.
    if component.create_response(ctx, response).await.is_err() {
        let followup = CreateInteractionResponseFollowup::new()
            .ephemeral(true)
            .content(content);
        if let Err(e) = component.create_followup(ctx, followup).await {
            log::error!("Failed to send the error of interaction '{custom_id}': {e}");
        }
    }
}
