use std::str::FromStr;

use serenity::all::{
    ActionRow, ActionRowComponent, Button, ButtonKind, ComponentInteraction, ComponentType,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateSelectMenuKind, CreateSelectMenuOption, RoleId,
};
use serenity::builder::{CreateActionRow, CreateButton, CreateSelectMenu};
use serenity::client::Context;

use crate::events::{
    FrameworkContext, character_stat_edit, parse_interaction_command, quests, send_ephemeral_reply,
    try_send_error_to_server,
};
use crate::shared::errors::CommandInvocationError;
use crate::shared::game_data::GameData;
use crate::shared::utility::channel_id_ext::ChannelIdExt;
use crate::shared::utility::message_splitting;
use crate::shared::{clunky_stuff, dice_rolls, emoji, permissions};
use crate::{Error, shared};
use backend::rolls::dice;

async fn get_game_data<'a>(
    framework: &'a FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> &'a GameData {
    framework
        .user_data
        .game
        .get_by_interaction(interaction, &framework.user_data.database)
        .await
}

pub async fn handle_button_interaction(
    framework: FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id.is_empty() {
        return Ok(());
    }

    let (command, args) = parse_interaction_command(interaction.data.custom_id.as_str());
    match command {
        "metronome" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;

            interaction
                .message
                .reply(
                    framework.serenity_context,
                    shared::metronome::get_metronome_text(game_data),
                )
                .await?;
        }
        "ignore" => {
            interaction
                .create_response(
                    framework.serenity_context,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .ephemeral(true)
                            .content("That tickles!"),
                    ),
                )
                .await?;
        }
        "learns-all" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;
            let pokemon = game_data.pokemon.get(args[0]).unwrap();
            let emoji = emoji::get_any_pokemon_emoji_with_space(
                framework.serenity_context,
                &framework.user_data.database,
                pokemon,
            )
            .await;
            for response_part in message_splitting::split_long_messages(
                pokemon.build_all_learnable_moves_list(emoji).into(),
            ) {
                interaction
                    .message
                    .reply(framework.serenity_context, response_part)
                    .await?;
            }
        }
        "efficiency" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;
            let pokemon = game_data.pokemon.get(args[0]).unwrap();
            let emoji = emoji::get_any_pokemon_emoji_with_space(
                framework.serenity_context,
                &framework.user_data.database,
                pokemon,
            )
            .await;
            interaction
                .message
                .reply(
                    framework.serenity_context,
                    &framework
                        .user_data
                        .game
                        .type_efficiency
                        .get_type_resistances_string(pokemon, emoji),
                )
                .await?;
        }
        "pokedex" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;
            let pokemon = game_data.pokemon.get(args[0]).unwrap();
            for response_part in
                message_splitting::split_long_messages(pokemon.build_pokedex_string())
            {
                interaction
                    .message
                    .reply(framework.serenity_context, response_part)
                    .await?;
            }
        }
        "moves" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;
            let pokemon = game_data.pokemon.get(args[0]).unwrap();
            let emoji = emoji::get_any_pokemon_emoji_with_space(
                framework.serenity_context,
                &framework.user_data.database,
                pokemon,
            )
            .await;
            interaction
                .create_followup(
                    framework.serenity_context,
                    clunky_stuff::create_learns_reply(pokemon, emoji)
                        .to_slash_followup_response(CreateInteractionResponseFollowup::new()),
                )
                .await?;
        }
        "abilities" => {
            disable_button_on_original_message(framework.serenity_context, interaction).await?;
            let game_data = get_game_data(&framework, interaction).await;
            let pokemon = game_data.pokemon.get(args[0]).unwrap();
            let emoji = emoji::get_any_pokemon_emoji_with_space(
                framework.serenity_context,
                &framework.user_data.database,
                pokemon,
            )
            .await;
            interaction
                .message
                .reply(
                    framework.serenity_context,
                    pokemon
                        .abilities
                        .build_ability_string(&emoji, &pokemon.name, &game_data.abilities)
                        .into(),
                )
                .await?;
        }
        "roll-dice" => {
            let query = dice::parse_query(args[0])
                .expect("This should always be a valid query in buttons!");
            let message = dice_rolls::render_roll(&query.roll(&mut rand::rng()));
            interaction
                .create_response(
                    framework.serenity_context,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content(message),
                    ),
                )
                .await?;
        }
        "quest-sign-up" => {
            quests::quest_sign_up::quest_sign_up(
                framework.serenity_context,
                interaction,
                framework.user_data,
                args,
            )
            .await?;
        }
        "quest-sign-out" => {
            quests::quest_sign_out::quest_sign_out(
                framework.serenity_context,
                interaction,
                framework.user_data,
            )
            .await?;
        }
        "quest-add-random-participants" => {
            quests::quest_add_random_participants::quest_add_random_participants(
                framework.serenity_context,
                interaction,
                framework.user_data,
            )
            .await?;
        }
        "quest-list-all-participants" => {
            quests::quest_list_all_participants::quest_list_all_participants(
                framework.serenity_context,
                interaction,
                framework.user_data,
            )
            .await?;
        }
        "quest-history" => {
            return post_quest_history(framework.serenity_context, &framework, interaction, args)
                .await;
        }
        "ce" => {
            character_stat_edit::handle_character_editor_command(
                framework.serenity_context,
                interaction,
                &framework.user_data.database,
                get_game_data(&framework, interaction).await,
                args,
            )
            .await?;
        }
        "toggle-role" => {
            toggle_role(framework.serenity_context, &framework, interaction, args).await?
        }
        &_ => {}
    }

    Ok(())
}

async fn toggle_role(
    context: &Context,
    framework: &FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
    args: Vec<&str>,
) -> Result<(), Error> {
    let guild_id = interaction.guild_id.unwrap();
    let Ok(role_id) = u64::from_str(args[0]) else {
        return Err(Box::new(
            CommandInvocationError::new(format!("Invalid role ID in request: {}", args[0]))
                .should_be_logged(),
        ));
    };
    let role_id = RoleId::new(role_id);
    let role = context.http.get_guild_role(guild_id, role_id).await?;

    if permissions::does_role_have_dangerous_permissions(&role) {
        return Err(Box::new(
            CommandInvocationError::new(format!(
                "Someone tried assigning themselves a role with dangerous permissions: {}",
                args[0]
            ))
            .should_be_logged(),
        ));
    }

    let member = interaction.member.clone().unwrap();
    let response: Result<String, String> = if member.roles.contains(&role_id) {
        if let Err(e) = member.remove_role(context, &role).await {
            Err(format!("Failed to remove the role {role}: {e}"))
        } else {
            Ok(format!("Removed the role {role}."))
        }
    } else if let Err(e) = member.add_role(context, &role).await {
        Err(format!("Failed to add the role {role}: {e}"))
    } else {
        Ok(format!("Assigned the role {role}."))
    };

    match response {
        Ok(response) => {
            let _ = send_ephemeral_reply(interaction, context, &response).await;
        }
        Err(error) => {
            let _ = send_ephemeral_reply(interaction, context, &error).await;
            try_send_error_to_server(context, guild_id, &framework.user_data.database, error).await;
        }
    }

    Ok(())
}

async fn post_quest_history(
    context: &Context,
    framework: &FrameworkContext<'_>,
    interaction: &&ComponentInteraction,
    args: Vec<&str>,
) -> Result<(), Error> {
    let Ok(character_id) = i64::from_str(args[0]) else {
        return Err(Box::new(
            CommandInvocationError::new(format!("Invalid character ID in request: {}", args[0]))
                .should_be_logged(),
        ));
    };

    match sqlx::query!(
        "SELECT quest_id FROM quest_completion WHERE character_id = ?",
        character_id
    )
    .fetch_all(&framework.user_data.database)
    .await
    {
        Ok(records) => {
            if records.is_empty() {
                let _ = send_ephemeral_reply(
                    interaction,
                    context,
                    "Seems like this character hasn't completed any quests yet!",
                )
                .await;
                return Ok(());
            }

            let mut result = String::from("### Quest History\n");

            for x in records {
                let channel_id = serenity::model::id::ChannelId::from(x.quest_id as u64);
                result.push_str(&channel_id.channel_id_link());
                result.push('\n');
            }

            result.push_str("\n(If any of these say 'Unknown', you need to tap on them to load the channel name. That's just how Discord works, sorry!)");

            for message in message_splitting::split_long_messages(result) {
                let _ = send_ephemeral_reply(interaction, context, &message).await;
            }

            Ok(())
        }
        Err(_) => Ok(()),
    }
}

async fn disable_button_on_original_message(
    context: &Context,
    interaction: &&ComponentInteraction,
) -> serenity::Result<()> {
    interaction
        .create_response(
            context,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new().components(
                    create_components_from_discord_components(
                        &interaction.message.components,
                        &interaction.data.custom_id,
                    ),
                ),
            ),
        )
        .await
}

fn create_components_from_discord_components(
    original_components: &Vec<ActionRow>,
    used_button_id: &String,
) -> Vec<CreateActionRow> {
    let mut result = Vec::new();

    for row in original_components {
        result.push(create_action_row_from_discord_components(
            row,
            used_button_id,
        ));
    }

    result
}

fn create_action_row_from_discord_components(
    row: &ActionRow,
    used_button_id: &String,
) -> CreateActionRow {
    let mut row_components = Vec::new();

    match row.components.first().unwrap() {
        ActionRowComponent::Button(_) => {
            for component in &row.components {
                match component {
                    ActionRowComponent::Button(button) => {
                        row_components
                            .push(create_button_from_discord_button(button, used_button_id));
                    }
                    ActionRowComponent::InputText(_) => todo!(),
                    ActionRowComponent::SelectMenu(_) => todo!(),
                    _ => todo!(),
                }
            }
            CreateActionRow::Buttons(row_components)
        }

        ActionRowComponent::SelectMenu(menu) => {
            let kind = match menu.kind {
                ComponentType::StringSelect => CreateSelectMenuKind::String {
                    options: menu
                        .options
                        .iter()
                        .map(|x| CreateSelectMenuOption::new(x.label.clone(), x.value.clone()))
                        .collect(),
                },
                ComponentType::UserSelect => todo!(),
                ComponentType::RoleSelect => todo!(),
                ComponentType::MentionableSelect => todo!(),
                ComponentType::ChannelSelect => todo!(),
                _ => todo!(),
            };

            let mut new_menu =
                CreateSelectMenu::new(menu.custom_id.clone().unwrap_or_default(), kind);

            if let Some(placeholder) = &menu.placeholder {
                new_menu = new_menu.placeholder(placeholder);
            }

            CreateActionRow::SelectMenu(new_menu)
        }
        ActionRowComponent::InputText(_) => todo!(),
        _ => todo!(),
    }
}

fn create_button_from_discord_button(button: &Button, used_button_id: &String) -> CreateButton {
    match &button.data {
        ButtonKind::Link { .. } => {
            todo!()
        }
        ButtonKind::NonLink { custom_id, style } => {
            let mut result = CreateButton::new(custom_id)
                .style(*style)
                .disabled(button.disabled || custom_id == used_button_id);

            if let Some(label) = &button.label {
                result = result.label(label);
            }

            result
        }
        ButtonKind::Premium { .. } => {
            todo!()
        }
    }
}
