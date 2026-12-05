//! `/status`

use crate::autocompletion::autocomplete_status_effect;
use crate::game_data_lookup::GameDataLookup;
use game_data::status_effect::StatusEffect;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display status effects
#[poise::command(slash_command)]
pub async fn status(
    ctx: PoiseContext<'_>,
    #[description = "Which status effect?"]
    #[rename = "name"]
    #[autocomplete = "autocomplete_status_effect"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(status_effect) = game_data.status_effects.get(&name.to_lowercase()) {
        ctx.say(render_status_effect(status_effect)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_status_effect(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_status_effect(status_effect: &StatusEffect) -> String {
    format!(
        "### {}\n*{}*\n- {}\n- {}\n- {}",
        status_effect.name,
        status_effect.description,
        status_effect.resist,
        status_effect.effect,
        status_effect.duration
    )
}

fn render_unknown_status_effect(name: &str) -> String {
    format!(
        "Unable to find a status effect named **{name}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_description_and_details() {
        let status_effect = StatusEffect {
            name: "Sleep".to_string(),
            description: "Zzz.".to_string(),
            resist: "Insight".to_string(),
            effect: "Cannot act.".to_string(),
            duration: "One scene".to_string(),
        };

        assert_eq!(
            render_status_effect(&status_effect),
            "### Sleep\n*Zzz.*\n- Insight\n- Cannot act.\n- One scene"
        );
    }
}
