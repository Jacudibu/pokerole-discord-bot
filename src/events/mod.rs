use crate::Error;
use crate::shared::data::Data;
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, FullEvent, GuildId, Interaction,
};
use serenity::client::Context;
use serenity::model::id::ChannelId;
use sqlx::{Pool, Sqlite};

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

async fn send_ephemeral_reply(
    interaction: &&ComponentInteraction,
    context: &Context,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            context,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .content(content),
            ),
        )
        .await?;
    Ok(())
}

async fn send_error(
    interaction: &&ComponentInteraction,
    context: &Context,
    content: &str,
) -> Result<(), Error> {
    send_ephemeral_reply(interaction, context, content).await
}

async fn try_send_error_to_server(
    ctx: &Context,
    guild: GuildId,
    database: &Pool<Sqlite>,
    message: impl Into<String>,
) {
    let guild_id_value = guild.get() as i64;
    let record = sqlx::query!(
        "SELECT action_log_channel_id FROM guild WHERE id = ?",
        guild_id_value
    )
    .fetch_one(database)
    .await;

    let Ok(record) = record else {
        return;
    };

    let Some(action_log_channel_id) = record.action_log_channel_id else {
        return;
    };

    let _ = ChannelId::new(action_log_channel_id as u64)
        .send_message(ctx, CreateMessage::new().content(message))
        .await;
}
