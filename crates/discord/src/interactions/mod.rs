//! Entry point for events. Handles the button and other component interactions which have been moved
//! out of the old code.
//! Everything not handled here is passed on to the old event handling.

pub mod dataset_select;
mod disable_button;
pub mod metronome;
pub mod pokemon_info;
pub mod quest;
pub mod roll_again;
pub mod stat_editor;
pub mod time_offset;
pub mod toggle_role;

use crate::error_log::send_error_to_log_channel;
use crate::events::{self, emoji_reaction, members};
use pokerole_discord_bot::{Data, Error};
use serenity::all::{FullEvent, Interaction};

type FrameworkContext<'a> = poise::FrameworkContext<'a, Data, Error>;

pub async fn handle_events(
    event: &FullEvent,
    framework: FrameworkContext<'_>,
) -> Result<(), Error> {
    if let FullEvent::InteractionCreate {
        interaction: Interaction::Component(component),
    } = event
    {
        if roll_again::is_roll_again(component) {
            return roll_again::handle(framework.serenity_context, component).await;
        }
        if time_offset::is_time_offset(component) {
            return time_offset::handle(framework.serenity_context, component, framework.user_data)
                .await;
        }
        if toggle_role::is_toggle_role(component) {
            return toggle_role::handle(framework.serenity_context, component, framework.user_data)
                .await;
        }
        let ctx = framework.serenity_context;
        let data = framework.user_data;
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
    }

    if let FullEvent::InteractionCreate {
        interaction: Interaction::Component(component),
    } = event
        && quest::is_quest_button(component)
    {
        return quest::handle(framework.serenity_context, component, framework.user_data).await;
    }

    let ctx = framework.serenity_context;
    let data = framework.user_data;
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
        _ => {}
    }

    pokerole_discord_bot::handle_events(event, framework).await
}
