use crate::autocompletion::autocomplete_pokemon;
use crate::lookups::pokemon_from_autocomplete_string;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::utils::MessageBuilder;

/// Scale a Pokémon's size and weight! Somewhat scientifically accurate. Probably.
#[poise::command(slash_command)]
pub async fn scale(
    ctx: PoiseContext<'_>,
    #[description = "Which Pokemon?"]
    #[rename = "pokemon"]
    #[autocomplete = "autocomplete_pokemon"]
    name: String,
    #[description = "To which percentage? (Whole number)"]
    #[min = 50_u8]
    #[max = 150_u8]
    percent: u8,
) -> Result<(), Error> {
    let pokemon = pokemon_from_autocomplete_string(&ctx, &name).await?;
    ctx.say(render_scaled(
        &pokemon.name,
        percent,
        &pokemon.height.scale(percent).to_string(),
        &pokemon.weight.scale(percent).to_string(),
    ))
    .await?;

    Ok(())
}

fn render_scaled(name: &str, percent: u8, height: &str, weight: &str) -> String {
    let mut builder = MessageBuilder::new();
    builder.push_bold_line(format!("{name} scaled to {percent}%"));
    builder.push_codeblock(format!("{height}   |   {weight}"), None);
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_scaled_pokemon() {
        let result = render_scaled("Pikachu", 50, "0.20m", "1.5kg");

        assert!(result.contains("Pikachu scaled to 50%"));
        assert!(result.contains("0.20m   |   1.5kg"));
    }
}
