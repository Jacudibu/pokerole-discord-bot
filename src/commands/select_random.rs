use crate::commands::Error;
use crate::shared::PoiseContext;
use backend::rolls::targets;

/// Get randomized targets from a comma separated list of targets.
#[poise::command(slash_command)]
pub async fn select_random(
    ctx: PoiseContext<'_>,
    #[description = "How many targets?"] amount: u8,
    #[description = "name1, name2, name3, name4..."] targets: String,
) -> Result<(), Error> {
    let random_targets = get_randomized_element_string(amount, targets);
    ctx.say(std::format!("**Targets**: {}", random_targets))
        .await?;
    Ok(())
}

fn get_randomized_element_string(amount: u8, csv: String) -> String {
    let targets = targets::split_csv(&csv);
    targets::pick_random(targets, usize::from(amount), &mut rand::rng()).join(", ")
}
