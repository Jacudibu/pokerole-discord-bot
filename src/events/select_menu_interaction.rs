use crate::events::FrameworkContext;
use crate::shared::errors::ParseError;
use crate::shared::response_builders::build_poke_stats_response;
use crate::shared::utility::dataset_selector::{DATASET_SELECT_ID, STATS_ID};
use crate::{Error, events};
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};

pub async fn handle_select_menu_interaction(
    framework: FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id.is_empty() {
        return Ok(());
    }

    let (command, _) = events::parse_interaction_command(interaction.data.custom_id.as_str());
    match command {
        DATASET_SELECT_ID => dataset_select(framework, interaction).await,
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
        framework.serenity_context,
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

    interaction
        .create_response(framework.serenity_context, message)
        .await?;

    Ok(())
}
