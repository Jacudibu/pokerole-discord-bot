use serenity::all::{ButtonStyle, CreateButton};

pub fn create_button(label: &str, custom_id: &str, is_disabled: bool) -> CreateButton {
    CreateButton::new(custom_id)
        .label(label)
        .style(ButtonStyle::Primary)
        .disabled(is_disabled)
}
