use crate::shared::game_data_lookup::GameDataLookup;

use serenity::all::{
    ActionRow, ActionRowComponent, Button, ButtonKind, ComponentInteraction, ComponentType,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateSelectMenuKind, CreateSelectMenuOption,
};
use serenity::builder::{CreateActionRow, CreateButton, CreateSelectMenu};
use serenity::client::Context;

use crate::events::{FrameworkContext, parse_interaction_command};
use crate::shared::utility::message_splitting;
use crate::shared::{clunky_stuff, emoji};
use crate::{Error, shared};
use game_data::GameData;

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
        &_ => {}
    }

    Ok(())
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
