//! `/nature`

use crate::autocompletion::autocomplete_nature;
use crate::game_data_lookup::GameDataLookup;
use game_data::nature::Nature;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display an Ability
#[poise::command(slash_command)]
pub async fn nature(
    ctx: PoiseContext<'_>,
    #[description = "Which nature?"]
    #[rename = "nature"]
    #[autocomplete = "autocomplete_nature"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(nature) = game_data.natures.get(&name.to_lowercase()) {
        ctx.say(render_nature(nature)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_nature(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_nature(nature: &Nature) -> String {
    format!(
        "### {}\n**Keywords**: {}\n*{}*",
        nature.name, nature.keywords, nature.description
    )
}

fn render_unknown_nature(name: &str) -> String {
    format!("Unable to find a nature named **{name}**, sorry!")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_name_keywords_and_description() {
        let nature = Nature {
            name: "Bold".to_string(),
            keywords: "Brave".to_string(),
            description: "Fears nothing.".to_string(),
        };

        assert_eq!(
            render_nature(&nature),
            "### Bold\n**Keywords**: Brave\n*Fears nothing.*"
        );
    }
}
