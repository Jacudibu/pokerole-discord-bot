use crate::autocompletion::autocomplete_weather;
use crate::game_data_lookup::GameDataLookup;
use game_data::weather::Weather;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Display the Weather
#[poise::command(slash_command)]
pub async fn weather(
    ctx: PoiseContext<'_>,
    #[description = "Which weather?"]
    #[rename = "name"]
    #[autocomplete = "autocomplete_weather"]
    name: String,
) -> Result<(), Error> {
    let game_data = ctx.data().game.get_by_context(&ctx).await;

    if let Some(weather) = game_data.weather.get(&name.to_lowercase()) {
        ctx.say(render_weather(weather)).await?;
    } else {
        let reply = CreateReply::default()
            .content(render_unknown_weather(&name))
            .ephemeral(true);
        ctx.send(reply).await?;
    }

    Ok(())
}

fn render_weather(weather: &Weather) -> String {
    format!(
        "### {} Weather\n*{}*\n{}",
        weather.name, weather.description, weather.effect
    )
}

fn render_unknown_weather(name: &str) -> String {
    format!(
        "Unable to find a weather condition named **{name}**, sorry! If that wasn't a typo, maybe it isn't implemented yet?"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_name_description_and_effect() {
        let weather = Weather {
            name: "Sunny".to_string(),
            description: "The sun is bright.".to_string(),
            effect: "Fire moves are stronger.".to_string(),
        };

        assert_eq!(
            render_weather(&weather),
            "### Sunny Weather\n*The sun is bright.*\nFire moves are stronger."
        );
    }

    #[test]
    fn renders_unknown_weather_with_the_entered_name() {
        assert_eq!(
            render_unknown_weather("Snwo"),
            "Unable to find a weather condition named **Snwo**, sorry! If that wasn't a typo, maybe it isn't implemented yet?"
        );
    }
}
