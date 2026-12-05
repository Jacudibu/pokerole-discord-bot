use crate::Error;
use crate::shared::data::Data;
use serenity::all::{ComponentInteraction, ComponentInteractionDataKind, FullEvent, Interaction};

mod button_interaction;
mod guild_member_removal;
mod select_menu_interaction;

type FrameworkContext<'a> = poise::FrameworkContext<'a, Data, Error>;

pub async fn handle_events<'a>(
    event: &FullEvent,
    framework: FrameworkContext<'a>,
) -> Result<(), Error> {
    match event {
        FullEvent::InteractionCreate { interaction } => {
            handle_interaction(framework, interaction).await
        }
        FullEvent::GuildMemberRemoval { guild_id, user, .. } => {
            guild_member_removal::handle_guild_member_removal(
                framework.serenity_context,
                framework.user_data,
                guild_id,
                user,
            )
            .await
        }
        _ => Ok(()),
    }
}

async fn handle_interaction(
    framework: FrameworkContext<'_>,
    interaction: &Interaction,
) -> Result<(), Error> {
    match interaction {
        Interaction::Component(component) => {
            handle_message_component_interaction(framework, component).await
        }
        _ => Ok(()),
    }
}

async fn handle_message_component_interaction(
    framework: FrameworkContext<'_>,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    match &interaction.data.kind {
        ComponentInteractionDataKind::Button => {
            button_interaction::handle_button_interaction(framework, &interaction).await?
        }
        ComponentInteractionDataKind::StringSelect { .. } => {
            select_menu_interaction::handle_select_menu_interaction(framework, &interaction).await?
        }
        ComponentInteractionDataKind::UserSelect { .. } => {}
        ComponentInteractionDataKind::RoleSelect { .. } => {}
        ComponentInteractionDataKind::MentionableSelect { .. } => {}
        ComponentInteractionDataKind::ChannelSelect { .. } => {}
        ComponentInteractionDataKind::Unknown(_) => {}
    }

    Ok(())
}

fn parse_interaction_command(custom_id: &str) -> (&str, Vec<&str>) {
    let mut split = custom_id.split('_');
    let command = split.next();
    let args: Vec<&str> = split.collect();

    (
        command.expect("Commands should never be empty at this point!"),
        args,
    )
}
