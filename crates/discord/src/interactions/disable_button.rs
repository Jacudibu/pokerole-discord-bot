//! Disables a button after it has been used, keeping the other components of the message.

use crate::Error;
use serenity::all::{
    ActionRow, ActionRowComponent, Button, ButtonKind, ComponentInteraction, ComponentType,
    Context, CreateActionRow, CreateButton, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption,
};

pub async fn disable_used_button(
    context: &Context,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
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
        .await?;
    Ok(())
}

fn create_components_from_discord_components(
    original_components: &[ActionRow],
    used_button_id: &str,
) -> Vec<CreateActionRow> {
    original_components
        .iter()
        .map(|row| create_action_row_from_discord_components(row, used_button_id))
        .collect()
}

fn create_action_row_from_discord_components(
    row: &ActionRow,
    used_button_id: &str,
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
                    ActionRowComponent::InputText(_) => todo!("not used right now"),
                    ActionRowComponent::SelectMenu(_) => todo!("not used right now"),
                    _ => todo!("not used right now"),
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
                ComponentType::UserSelect => todo!("not used right now"),
                ComponentType::RoleSelect => todo!("not used right now"),
                ComponentType::MentionableSelect => todo!("not used right now"),
                ComponentType::ChannelSelect => todo!("not used right now"),
                _ => todo!("not used right now"),
            };

            let mut new_menu =
                CreateSelectMenu::new(menu.custom_id.clone().unwrap_or_default(), kind);

            if let Some(placeholder) = &menu.placeholder {
                new_menu = new_menu.placeholder(placeholder);
            }

            CreateActionRow::SelectMenu(new_menu)
        }
        ActionRowComponent::InputText(_) => todo!("not used right now"),
        _ => todo!("not used right now"),
    }
}

fn create_button_from_discord_button(button: &Button, used_button_id: &str) -> CreateButton {
    match &button.data {
        ButtonKind::Link { .. } => {
            todo!("not used right now")
        }
        ButtonKind::NonLink { custom_id, style } => {
            let mut result = CreateButton::new(custom_id)
                .style(*style)
                .disabled(button.disabled || custom_id.as_str() == used_button_id);

            if let Some(label) = &button.label {
                result = result.label(label);
            }

            result
        }
        ButtonKind::Premium { .. } => {
            todo!("not used right now")
        }
    }
}
