//! `/item`

use crate::autocompletion::autocomplete_item;
use crate::game_data_lookup::GameDataLookup;
use game_data::item::Item;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display item description
#[poise::command(slash_command)]
pub async fn item(
    ctx: PoiseContext<'_>,
    #[description = "Which item?"]
    #[rename = "name"]
    #[autocomplete = "autocomplete_item"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(item) = game_data.items.get(&name.to_lowercase()) {
        ctx.say(render_item(item)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_item(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_item(item: &Item) -> String {
    let mut result = format!("### {}\n", item.name);

    if let Some(health_restored) = item.health_restored {
        result.push_str(&format!("**Health Restored**: {health_restored}\n"));
    }
    if let Some(price) = item.price {
        result.push_str(&format!("**Price**: {price}\n"));
    }
    if !item.category.is_empty() {
        result.push_str(&format!("**Category**: {}\n", item.category));
    }
    result.push_str(&item.description);

    result
}

fn render_unknown_item(name: &str) -> String {
    format!("Unable to find an item named **{name}**, sorry!")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn potion() -> Item {
        Item {
            name: "Potion".to_string(),
            price: None,
            description: "Heals.".to_string(),
            category: String::new(),
            single_use: true,
            health_restored: None,
        }
    }

    #[test]
    fn renders_only_name_and_description_without_details() {
        assert_eq!(render_item(&potion()), "### Potion\nHeals.");
    }

    #[test]
    fn renders_all_details() {
        let item = Item {
            price: Some(100),
            category: "Medicine".to_string(),
            health_restored: Some(2),
            ..potion()
        };

        assert_eq!(
            render_item(&item),
            "### Potion\n**Health Restored**: 2\n**Price**: 100\n**Category**: Medicine\nHeals."
        );
    }
}
