//! What the attack commands have in common.

use crate::dice_rolls::render_roll;
use backend::rolls::attack::Hit;
use backend::rolls::dice::{DEFAULT_CRIT_DIE_COUNT, RollResult};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use rand::prelude::IndexedRandom;

pub fn pick_random(from: &'static [&'static str]) -> &'static str {
    from.choose(&mut rand::rng())
        .expect("This should never be empty!")
}

/// A roll on a single line.
pub fn render_inline(result: &RollResult) -> String {
    render_roll(result).replace('\n', " – ")
}

pub fn render_status_effects(hit: &Hit, prefix: &str) -> String {
    [("", &hit.status_effect), ("#2 ", &hit.second_status_effect)]
        .into_iter()
        .filter_map(|(number, result)| {
            let result = render_inline(result.as_ref()?);
            Some(format!(
                "{prefix}**Status Effect {number}roll**: {result}\n"
            ))
        })
        .collect()
}

pub fn append_crit_stat_if_changed(message: &mut String, crit_die_count: u8) {
    if crit_die_count != DEFAULT_CRIT_DIE_COUNT {
        if crit_die_count > 0 {
            message.push_str(&format!(" | {crit_die_count}x6 required for crit"));
        } else {
            message.push_str(" | guaranteed critical hit");
        }
    }
}

/// Only visible to the user, as there is nothing to roll.
pub async fn reply_instant_miss(ctx: PoiseContext<'_>, mut header: String) -> Result<(), Error> {
    header.push_str("### That'd be an instant-miss! Did you typo your accuracy dies?");
    ctx.send(CreateReply::default().content(header).ephemeral(true))
        .await?;
    Ok(())
}
