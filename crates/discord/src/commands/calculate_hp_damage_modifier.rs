use crate::{Error, PoiseContext};
use backend::rolls::hp_thresholds::hp_thresholds;

/// Use this to calculate your die count for reversal and other HP based moves
#[poise::command(slash_command)]
pub async fn calculate_hp_damage_modifier(
    ctx: PoiseContext<'_>,
    #[description = "What's your max HP?"]
    #[min = 1_u8]
    max_hp: u8,
) -> Result<(), Error> {
    ctx.say(render_thresholds(max_hp, hp_thresholds(max_hp)))
        .await?;
    Ok(())
}

fn render_thresholds(max_hp: u8, thresholds: [u8; 4]) -> String {
    format!(
        "With {} max hp, you have the following die thresholds depending on your current hp: ```
{:>2} - {:>2} -> 1 dice
{:>2} - {:>2} -> 2 dice
{:>2} - {:>2} -> 3 dice
{:>2} - {:>2} -> 4 dice
{:>2} - {:>2} -> 5 dice
```",
        max_hp,
        thresholds[0],
        max_hp.saturating_sub(1),
        thresholds[1],
        thresholds[0],
        thresholds[2],
        thresholds[1],
        thresholds[3],
        thresholds[2],
        1,
        thresholds[3],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_thresholds() {
        assert_eq!(
            "With 10 max hp, you have the following die thresholds depending on your current hp: ```
 8 -  9 -> 1 dice
 6 -  8 -> 2 dice
 4 -  6 -> 3 dice
 2 -  4 -> 4 dice
 1 -  2 -> 5 dice
```",
            render_thresholds(10, [8, 6, 4, 2])
        );
    }
}
