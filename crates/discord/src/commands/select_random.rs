use backend::rolls::targets;
use pokerole_discord_bot::{Error, PoiseContext};

/// Get randomized targets from a comma separated list of targets.
#[poise::command(slash_command)]
pub async fn select_random(
    ctx: PoiseContext<'_>,
    #[description = "How many targets?"] amount: u8,
    #[description = "name1, name2, name3, name4..."] targets: String,
) -> Result<(), Error> {
    let selected = targets::pick_random(
        targets::split_csv(&targets),
        usize::from(amount),
        &mut rand::rng(),
    );
    ctx.say(render_targets(&selected.join(", "))).await?;
    Ok(())
}

fn render_targets(targets: &str) -> String {
    format!("**Targets**: {targets}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_targets() {
        assert_eq!("**Targets**: Ash, Gary", render_targets("Ash, Gary"));
    }
}
