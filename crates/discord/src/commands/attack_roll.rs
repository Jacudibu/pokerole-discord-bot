use backend::attack::{self, Attack, AttackRequest, NotEnoughAccuracyDice};
use backend::dice::{DEFAULT_CRIT_DIE_COUNT, RollResult};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext, append_crit_stat_if_changed, render_roll};
use rand::prelude::IndexedRandom;

/// Quickly get the results for attack actions.
#[poise::command(slash_command)]
pub async fn attack_roll(
    ctx: PoiseContext<'_>,
    #[description = "How many accuracy dies should be rolled?"]
    #[min = 1_u8]
    #[max = 40_u8]
    accuracy_dies: u8,
    #[description = "How many damage dies should be rolled?"]
    #[min = 0_u8]
    #[max = 40_u8]
    damage_dies: u8,
    #[description = "How many 6's are required to crit."]
    #[min = 0_u8]
    #[max = 5_u8]
    crit_6_count: Option<u8>,
    #[description = "How many status effect dies should be rolled?"]
    #[min = 0_u8]
    #[max = 5_u8]
    status_effect_dies: Option<u8>,
    #[description = "How many status effect dies should be rolled for a second status effect?"]
    #[min = 0_u8]
    #[max = 5_u8]
    status_effect_dies_2: Option<u8>,
    #[description = "Add an accuracy reduction. Defaults to 0."]
    #[min = 1_u8]
    #[max = 10_u8]
    accuracy_reduction: Option<u8>,
) -> Result<(), Error> {
    let request = AttackRequest {
        accuracy_dice: accuracy_dies,
        damage_dice: damage_dies,
        accuracy_reduction: accuracy_reduction.unwrap_or(0),
        crit_die_count: crit_6_count.unwrap_or(DEFAULT_CRIT_DIE_COUNT),
        status_effect_dice: status_effect_dies,
        second_status_effect_dice: status_effect_dies_2,
    };

    // The rng must be dropped before the next await.
    let result = attack::attack(&request, &mut rand::rng());
    let attack = match result {
        Ok(attack) => attack,
        Err(NotEnoughAccuracyDice) => {
            let message = render_instant_miss(&request);
            ctx.send(CreateReply::default().content(message).ephemeral(true))
                .await?;
            return Ok(());
        }
    };

    let commentary = commentary_for(&request, &attack).map(pick_random);
    let message = render_attack(&request, &attack, commentary);

    ctx.defer().await?;
    ctx.reply(message).await?;
    Ok(())
}

fn commentary_for(request: &AttackRequest, attack: &Attack) -> Option<&'static [&'static str]> {
    let Some(hit) = &attack.hit else {
        return Some(&COMPLETE_MISS_COMMENTARY);
    };

    match &hit.damage {
        Some(damage) if damage.success_count == 0 => Some(&ZERO_DAMAGE_COMMENTARY),
        Some(damage) if damage.success_count == request.damage_dice => Some(&ALL_HIT_COMMENTARY),
        _ => None,
    }
}

fn pick_random(from: &'static [&'static str]) -> &'static str {
    from.choose(&mut rand::rng())
        .expect("This should never be empty!")
}

fn render_header(request: &AttackRequest) -> String {
    let mut message = format!(
        "### Attack roll.\nParameters: Accuracy dies: {} | Required Accuracy: {} | Damage dies: {}",
        request.accuracy_dice,
        request.required_accuracy(),
        request.damage_dice
    );
    append_crit_stat_if_changed(&mut message, request.crit_die_count);
    message.push_str("\n\n");
    message
}

fn render_instant_miss(request: &AttackRequest) -> String {
    let mut message = render_header(request);
    message.push_str("### That'd be an instant-miss! Did you typo your accuracy dies?");
    message
}

/// The commentary follows the roll it is about: the accuracy roll on a miss, otherwise the damage.
fn render_attack(request: &AttackRequest, attack: &Attack, commentary: Option<&str>) -> String {
    let commentary = commentary
        .map(|text| format!("*{text}*\n"))
        .unwrap_or_default();
    let mut message = render_header(request);
    message.push_str(&format!(
        "**Accuracy roll**: {} ({} needed)\n",
        render_inline(&attack.accuracy),
        request.required_accuracy()
    ));

    let Some(hit) = &attack.hit else {
        message.push_str(&commentary);
        return message;
    };

    if let Some(damage) = &hit.damage {
        let maybe_crit = if attack.accuracy.is_critical_hit {
            "(+CRIT)"
        } else {
            ""
        };
        message.push_str(&format!(
            "**Damage roll**: {} {maybe_crit}\n",
            render_inline(damage)
        ));
        message.push_str(&commentary);
    }

    for (number, status_effect) in [("", &hit.status_effect), ("#2 ", &hit.second_status_effect)] {
        if let Some(result) = status_effect {
            message.push_str(&format!(
                "**Status Effect {number}roll**: {}\n",
                render_inline(result)
            ));
        }
    }

    message
}

fn render_inline(result: &RollResult) -> String {
    render_roll(result).replace('\n', " – ")
}

const ALL_HIT_COMMENTARY: [&str; 51] = [
    "Boom! Right on the money!",
    "That hit like a truck full of determination!",
    "No mercy, no misses — just pure power!",
    "Everything connected — and then some!",
    "An absolute textbook strike!",
    "That one echoed through the arena!",
    "A flawless execution!",
    "That’s gotta sting!",
    "Did you see the form on that hit?",
    "Maximum efficiency, maximum pain!",
    "All power, all precision!",
    "A beautiful example of doing everything right!",
    "That hit was art. Violent art.",
    "A picture-perfect strike!",
    "Critical technique, zero hesitation!",
    "Direct hit! Devastation confirmed!",
    "No wasted motion — just results.",
    "That one’s going in the highlight reel!",
    "An absolute home run!",
    "Full marks for pain delivery!",
    "Bang! Everything hit like a dream.",
    "They brought the pain. And then brought more.",
    "One clean strike — total devastation!",
    "Damage dice? More like damage destiny.",
    "That opponent felt all of it.",
    "When they land it, they really land it.",
    "If that’s not power, I don’t know what is.",
    "They hit with the force of storytelling momentum!",
    "No hesitation, no forgiveness.",
    "Who gave them permission to hit that hard?",
    "It was as if the universe wanted that hit to land.",
    "Their opponent is questioning life choices.",
    "Absolutely obliterated!",
    "That was just... disrespectfully effective.",
    "A demolition in one strike!",
    "Ten out of ten — from every angle.",
    "Ruthless. Precise. Beautiful.",
    "A jaw-dropper of a hit!",
    "You could hear that from the next region.",
    "An attack worthy of a championship belt.",
    "That one broke the sound barrier.",
    "Delivered with love... and incredible force.",
    "Total commitment. Total damage.",
    "They didn't just hit — they made a statement.",
    "They made the battlefield their canvas.",
    "That was the move they practiced all week.",
    "Their opponent’s soul left the building.",
    "One hit. All heart.",
    "Perfect timing, perfect strike.",
    "They hit the sweet spot so hard it cracked.",
    "Someone’s going to feel that tomorrow — and next week.",
];

const ZERO_DAMAGE_COMMENTARY: [&str; 51] = [
    "That hit looked way cooler than it felt.",
    "Made contact, did nothing.",
    "It's like a handshake. With dramatic flair.",
    "A friendly reminder, not a threat.",
    "It technically hit, yes.",
    "That was a very polite attack.",
    "Their opponent barely blinked.",
    "All sizzle, no steak.",
    "Damage output: theatrical, but ineffective.",
    "Hit confirmed. Impact denied.",
    "That did more to the air than the target.",
    "That was more of a statement than an attack.",
    "They grazed their opponent’s confidence, maybe.",
    "It was like a warning shot. But worse.",
    "They touched victory... and immediately let go.",
    "They dealt zero damage and zero dignity.",
    "That hit will echo forever... in embarrassment.",
    "Their opponent is confused but unharmed.",
    "No damage, but so much effort!",
    "Could’ve been something. Wasn’t.",
    "That was an emotional tap, not a real one.",
    "I think their opponent just shrugged it off.",
    "Well, they made their point. Sort of.",
    "Like being hit with a rolled-up napkin.",
    "Even the referee winced... from awkwardness.",
    "That hit was legally classified as 'gentle'.",
    "Perfect aim. Pathetic damage.",
    "Technically correct — the worst kind of correct.",
    "They hit them like a wet leaf.",
    "A dramatic flourish with no follow-through.",
    "They tried to hurt them. The universe said no.",
    "One strike. Zero impact.",
    "All that effort for a friendly tap.",
    "That did more to their own confidence.",
    "Even the target looked surprised to be untouched.",
    "Like punching a memory foam mattress.",
    "That was basically a high five.",
    "They hit with the intensity of a lullaby.",
    "The air moved more than the target did.",
    "Just a soft little nudge of failure.",
    "That hit landed... emotionally.",
    "A glancing blow on the opponent's patience.",
    "Like blowing a raspberry in combat.",
    "Definitely not worth the energy cost.",
    "Even the damage dice are embarrassed.",
    "At least they practiced the motion.",
    "If disappointment were a stat, it's maxed out.",
    "A good swing. A better letdown.",
    "The target barely noticed the breeze.",
    "Maybe next time try hurting them?",
    "That hit was the nicest thing they’ve ever done in battle.",
];

const COMPLETE_MISS_COMMENTARY: [&str; 50] = [
    "Oof — not even close!",
    "They just attacked the idea of the target.",
    "A masterclass in missing.",
    "The only thing they hit was their pride.",
    "That was... aspirational.",
    "Air got obliterated. The opponent? Not so much.",
    "Someone’s going to pretend that was intentional.",
    "That target was in a different timezone.",
    "Their opponent didn’t even blink.",
    "Even gravity dodged that one.",
    "That was a warning shot. Hopefully.",
    "They attacked the memory of the opponent.",
    "An aggressive display of spatial misunderstanding.",
    "A truly strategic use of failure.",
    "New Olympic event: synchronized whiffing!",
    "If you don’t hit, you can’t miss... oh wait.",
    "They aimed with their soul. Unfortunately.",
    "The ghost of that move might haunt someone someday.",
    "Nowhere near. But very confidently so.",
    "A flawless display of bad luck.",
    "The floor took a lot of damage. The target? Not so much.",
    "That was like yelling into the void — but with effort.",
    "Worthy of mockery!",
    "It was an attack. It just wasn’t a good one.",
    "They've mastered the art of missing with style.",
    "A swing, a spin, a total fail!",
    "Was that a feint? No? Just a miss? Okay.",
    "They had one job.",
    "Even their shadow is shaking its head.",
    "I've seen better aim from a fellow Magikarp!",
    "That was less an attack, more a motion.",
    "Wind resistance: 1. Accuracy: 0.",
    "They missed and emotionally damaged the audience.",
    "That strike is now in orbit.",
    "Someone just facepalmed.",
    "An elegant miss, if nothing else.",
    "The attack landed in an alternate dimension.",
    "They used Foresight... but forgot to hit.",
    "That wasn’t a move — that was wishful thinking.",
    "They missed so hard it created a gust.",
    "Nobody knows what they were aiming at.",
    "Their Pokémon looked proud... but why?",
    "The opponent politely applauded the attempt.",
    "If you miss with flair, does it count?",
    "The miss was so clean it deserves a replay.",
    "They wrote a love letter to failure.",
    "That attack had commitment, just no accuracy.",
    "They boldly struck nothing at all.",
    "It looked cool. Shame about the result.",
    "It missed, but the drama was top tier.",
];

#[cfg(test)]
mod tests {
    use super::*;
    use backend::attack::Hit;
    use backend::dice::DiceQuery;

    fn request() -> AttackRequest {
        AttackRequest {
            accuracy_dice: 2,
            damage_dice: 1,
            accuracy_reduction: 0,
            crit_die_count: DEFAULT_CRIT_DIE_COUNT,
            status_effect_dice: Some(1),
            second_status_effect_dice: None,
        }
    }

    fn d6(values: Vec<u8>) -> RollResult {
        DiceQuery::new(Some(values.len() as u8), None, None, None).evaluate(values)
    }

    #[test]
    fn renders_miss() {
        let attack = Attack {
            accuracy: d6(vec![1, 2]),
            hit: None,
        };

        assert_eq!(
            "### Attack roll.\nParameters: Accuracy dies: 2 | Required Accuracy: 1 | Damage dies: 1\n\n\
             **Accuracy roll**: 2d6 — 1, 2 – **0** Successes... (1 needed)\n\
             *Oh no*\n",
            render_attack(&request(), &attack, Some("Oh no"))
        );
    }

    #[test]
    fn renders_hit() {
        let attack = Attack {
            accuracy: d6(vec![4, 2]),
            hit: Some(Hit {
                damage: Some(d6(vec![5])),
                status_effect: Some(d6(vec![3])),
                second_status_effect: None,
            }),
        };

        assert_eq!(
            "### Attack roll.\nParameters: Accuracy dies: 2 | Required Accuracy: 1 | Damage dies: 1\n\n\
             **Accuracy roll**: 2d6 — **4**, 2 – **1** Success. (1 needed)\n\
             **Damage roll**: 1d6 — **5** – **1** Success. \n\
             *Boom*\n\
             **Status Effect roll**: 1d6 — 3 – **0** Successes...\n",
            render_attack(&request(), &attack, Some("Boom"))
        );
    }
}
