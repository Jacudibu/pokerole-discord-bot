use crate::events::FrameworkContext;
use crate::shared::SerenityContext;
use crate::shared::errors::ParseError;
use crate::shared::response_builders::build_poke_stats_response;
use crate::shared::utility::dataset_selector::{DATASET_SELECT_ID, STATS_ID};
use crate::{Error, events};
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};
use serenity::client::Context;

pub async fn handle_select_menu_interaction(
    context: &SerenityContext,
    framework: FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id.is_empty() {
        return Ok(());
    }

    let (command, _) = events::parse_interaction_command(interaction.data.custom_id.as_str());
    match command {
        DATASET_SELECT_ID => dataset_select(context, framework, interaction).await,
        "timestamp-offset" => timestamp_offset(context, framework, interaction).await,
        _ => Ok(()),
    }
}

fn extract_interaction_args(
    interaction: &ComponentInteractionDataKind,
) -> Result<Vec<String>, Error> {
    let selected_value = match interaction {
        ComponentInteractionDataKind::StringSelect { values } => values.first(),
        _ => None,
    };

    let Some(selected_value) = selected_value else {
        return Err(Box::new(ParseError::new(format!(
            "Unable to parse selected value. Weird stuff. Interaction data: {:?}",
            interaction
        ))));
    };

    Ok(selected_value.split("_").map(|x| x.to_string()).collect())
}

async fn dataset_select(
    context: &SerenityContext,
    framework: FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> Result<(), Error> {
    let args = extract_interaction_args(&interaction.data.kind)?;

    if args.len() != 3 {
        return Err(ParseError::new(format!("Unexpected arguments: {args:?}")).into());
    }

    let desired_dataset_id = args[0].parse::<i64>()?;
    let command = &args[1];
    let name = &args[2];

    let user_id = interaction.user.id.get() as i64;
    let _ = sqlx::query!(
        "UPDATE user SET last_data_source_id = ? WHERE id = ?",
        desired_dataset_id,
        user_id
    )
    .execute(&framework.user_data.database)
    .await;

    let (content, components) = build_poke_stats_response(
        context,
        &framework.user_data.game,
        interaction.user.id,
        interaction.guild_id,
        &framework.user_data.database,
        &name,
    )
    .await?;

    let message = match command.as_str() {
        STATS_ID => CreateInteractionResponse::UpdateMessage(CreateInteractionResponseMessage::new()
            .content(content)
            .components(components)),
        _ => CreateInteractionResponse::Message(CreateInteractionResponseMessage::new()
            .content("Dataset updated.\n\
                Auto-updating whatever you are seeing in the previous message here is not yet implemented, \
                but if you run the command again (just press up on your keyboard), it will use the selected dataset.")),
    };

    interaction.create_response(context, message).await?;

    Ok(())
}

async fn timestamp_offset(
    context: &Context,
    framework: FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> Result<(), Error> {
    let args = extract_interaction_args(&interaction.data.kind)?;

    if args.len() != 2 {
        return Err(ParseError::new(format!("Unexpected arguments: {args:?}")).into());
    }

    let hours = args[0].parse::<i32>()?;
    let minutes = args[1].parse::<i32>()?;

    let user_id = interaction.user.id.get() as i64;
    let user = sqlx::query!(
        "SELECT setting_time_offset_hours, setting_time_offset_minutes FROM user WHERE id = ?",
        user_id
    )
    .fetch_one(&framework.user_data.database)
    .await;

    match user {
        Ok(_) => {
            let result = sqlx::query!(
                "UPDATE user SET setting_time_offset_hours = ?, setting_time_offset_minutes = ? WHERE id = ?",
                hours,
                minutes,
                user_id
                ).execute(&framework.user_data.database).await;
            if result.is_ok() && result?.rows_affected() == 1 {
                events::send_ephemeral_reply(
                    interaction,
                    context,
                    "Successfully set your local time!",
                )
                .await?;
                Ok(())
            } else {
                events::send_error(
                    interaction,
                    context,
                    "Unable to update your time offsets. Mh! Weird.",
                )
                .await?;
                Ok(())
            }
        }
        Err(_) => {
            let result = sqlx::query!(
                "INSERT INTO user (id, setting_time_offset_hours, setting_time_offset_minutes) VALUES (?, ?, ?) RETURNING id",
                user_id,
                hours,
                minutes,
                ).fetch_one(&framework.user_data.database).await;

            if result.is_ok() {
                events::send_ephemeral_reply(
                    interaction,
                    context,
                    "Successfully set your local time!",
                )
                .await?;
                Ok(())
            } else {
                events::send_error(
                    interaction,
                    context,
                    "Unable to create a user entry for you. Mh! Weird.",
                )
                .await?;
                Ok(())
            }
        }
    }
}
