use crate::commands::roll_rendering::{
    append_crit_stat_if_changed, pick_random, render_inline, reply_instant_miss,
};
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::rolls::attack::NotEnoughAccuracyDice;
use backend::rolls::dice::DEFAULT_CRIT_DIE_COUNT;
use backend::rolls::successive_action::{self, Action, ActionKind, ActionRequest};

/// The choices offered by Discord for [ActionKind].
#[derive(Clone, Copy, poise::ChoiceParameter)]
pub enum SuccessiveActionKind {
    Successive,
    Double,
    Triple,
}

impl From<SuccessiveActionKind> for ActionKind {
    fn from(value: SuccessiveActionKind) -> Self {
        match value {
            SuccessiveActionKind::Successive => ActionKind::Successive,
            SuccessiveActionKind::Double => ActionKind::Double,
            SuccessiveActionKind::Triple => ActionKind::Triple,
        }
    }
}

/// Roll multiple dice to quickly get the results for successive actions.
#[poise::command(slash_command)]
#[allow(clippy::too_many_arguments)]
pub async fn successive_action_roll(
    ctx: PoiseContext<'_>,
    #[description = "What kind of successive action move are we using?"]
    action_kind: SuccessiveActionKind,
    #[description = "How many accuracy dies do we have initially?"]
    #[min = 1_u8]
    #[max = 40_u8]
    accuracy_dies: u8,
    #[description = "How many damage dies do we have initially?"]
    #[min = 0_i16]
    #[max = 40_i16]
    damage_dies: i16,
    #[description = "Add an initial accuracy reduction. Defaults to 0."]
    #[min = 1_u8]
    #[max = 10_u8]
    base_accuracy_reduction: Option<u8>,
    #[description = "Override for how many accuracy dies are removed per success."]
    #[min = 1_u8]
    #[max = 100_u8]
    accuracy_reduction_per_success: Option<u8>,
    #[description = "Override for how many damage dies are added per success. Can be negative to instead remove some."]
    #[min = -2_i8]
    #[max = 2_i8]
    damage_change_per_roll: Option<i8>,
    #[description = "Override for how many 6 are required to land a critical hit. Defaults to 3."]
    #[min = 0_u8]
    #[max = 5_u8]
    crit_6_count: Option<u8>,
) -> Result<(), Error> {
    let kind = ActionKind::from(action_kind);
    let request = ActionRequest {
        kind,
        accuracy_dice: accuracy_dies,
        damage_dice: u8::try_from(damage_dies).unwrap_or(0),
        accuracy_reduction: base_accuracy_reduction.unwrap_or(0),
        accuracy_reduction_per_roll: accuracy_reduction_per_success
            .unwrap_or(kind.default_accuracy_reduction_per_roll()),
        damage_change_per_roll: damage_change_per_roll.unwrap_or(0),
        crit_die_count: crit_6_count.unwrap_or(DEFAULT_CRIT_DIE_COUNT),
    };

    // The rng must be dropped before the next await.
    let result = successive_action::successive_action(&request, &mut rand::rng());
    let action = match result {
        Ok(action) => action,
        Err(NotEnoughAccuracyDice) => {
            return reply_instant_miss(ctx, render_header(&request)).await;
        }
    };
    let message = render_action(&request, &action, pick_random);

    ctx.defer().await?;
    for message in split_long_messages(message) {
        ctx.reply(message).await?;
    }
    Ok(())
}

fn render_header(request: &ActionRequest) -> String {
    let kind = match request.kind {
        ActionKind::Successive => "Successive",
        ActionKind::Double => "Double",
        ActionKind::Triple => "Triple",
    };
    let mut message = format!(
        "### {kind} Action roll.\nParameters: Accuracy dies: {} | Required Accuracy: {}+{} per success | Damage dies: {}",
        request.accuracy_dice,
        request.required_accuracy(),
        request.accuracy_reduction_per_roll,
        request.damage_dice
    );
    if request.damage_change_per_roll > 0 {
        message.push_str(&format!("+{} per roll", request.damage_change_per_roll));
    }
    append_crit_stat_if_changed(&mut message, request.crit_die_count);
    message.push('\n');
    message
}

fn render_action(
    request: &ActionRequest,
    action: &Action,
    mut commentary: impl FnMut(&'static [&'static str]) -> &'static str,
) -> String {
    let mut message = render_header(request);
    message.push_str("### Accuracy rolls:\n");
    for (index, roll) in action.accuracy_rolls.iter().enumerate() {
        message.push_str(&format!(
            "**Roll #{}**: {} ({} needed)\n",
            index + 1,
            render_inline(&roll.result),
            roll.required
        ));
    }

    let hit_count = action.hit_count();
    if hit_count == 0 {
        let text = commentary(&COMPLETE_MISS_COMMENTARY);
        message.push_str(&format!("**Missing completely!** *{text}*"));
        return message;
    }
    if hit_count == 1 {
        let text = commentary(&SINGLE_HIT_COMMENTARY);
        message.push_str(&format!("**Succeeding once!** *{text}*\n"));
    } else {
        message.push_str(&format!("Succeeding a total of **{hit_count}** times!\n"));
    }

    if action.damage_rolls.is_empty() {
        return message;
    }

    message.push_str("### Damage rolls:\n");
    for (index, damage) in action.damage_rolls.iter().enumerate() {
        // The n-th damage roll shows the crit of the n-th accuracy roll.
        let maybe_crit = if action.accuracy_rolls[index].result.is_critical_hit {
            "(+CRIT)"
        } else {
            ""
        };
        message.push_str(&format!(
            "**Roll #{}**: {} {maybe_crit}\n",
            index + 1,
            render_inline(damage)
        ));
    }
    message.push('\n');

    let damage_success_count: u16 = action
        .damage_rolls
        .iter()
        .map(|x| u16::from(x.success_count))
        .sum();
    if damage_success_count == 0 {
        let hit_text = match hit_count {
            1 => "once".to_string(),
            2 => "twice".to_string(),
            3 => "thrice".to_string(),
            x => format!("{x} times"),
        };
        let text = commentary(&ZERO_DAMAGE_COMMENTARY);
        message.push_str(&format!("**Hitting the target {hit_text}!** *{text}*"));
    } else {
        let attack_string = if hit_count == 1 { "attack" } else { "attacks" };
        message.push_str(&format!("Yielding a total of **{damage_success_count}** successful damage rolls over **{hit_count} {attack_string}**!\n"));
    }

    message
}

const COMPLETE_MISS_COMMENTARY: [&str; 50] = [
    "Hey, that looked kinda funny!",
    "Huh, did they try to do something?",
    "Uh-oh!",
    "Gotta work a little harder on that hand-eye coordination!",
    "All bark, no bite!",
    "The wind felt that more than the target did.",
    "Swing and a miss!",
    "Their opponent yawns... dramatically.",
    "Whiff! Not even close!",
    "Somewhere, a coach is crying.",
    "They really committed to... whatever that was.",
    "They might have hit themselves by accident!",
    "Well, the floor took a lot of damage!",
    "That's one way to air out the arena.",
    "A noble effort. Very noble. Very missy.",
    "I think the target blinked and dodged all of it.",
    "They just invented a brand-new dance move!",
    "Spectators are unsure if that was an attack or performance art.",
    "A flawless display of enthusiasm!",
    "Clearly, this Pokémon is practicing social distancing.",
    "If they were aiming for the sky, they nailed it.",
    "It’s super effective—against empty space!",
    "Some attacks are dodged. This one... dodged itself.",
    "Their opponent didn’t even flinch.",
    "It's the thought that counts.",
    "If flailing was a strategy, they’d be winning!",
    "They missed everything but the spotlight.",
    "Air punches? Stylish. Effective? Not so much.",
    "That was some top-tier shadow boxing.",
    "Their attacks are evolving... into interpretive dance.",
    "A truly harmless rampage.",
    "I’ve seen tumbleweeds hit harder.",
    "They must've trained with a blindfold.",
    "Their energy was unmatched. Their accuracy? Not so much.",
    "You could almost hear a sad trombone playing.",
    "Did they just faint from embarrassment?",
    "Was that... a decoy attack? No? Oh.",
    "They’re just helping to stir the breeze.",
    "Even the announcer missed what that was supposed to be.",
    "That was more flail than fight.",
    "A full combo... of flops.",
    "I think the target waved back out of pity.",
    "New record for least threatening attack!",
    "That was less ‘battle’ and more ‘jazz hands’.",
    "It looked dangerous... for a second.",
    "On the bright side, nobody got hurt!",
    "Well, at least the ground is scared now.",
    "They missed with confidence. That’s something.",
    "Maybe they’re just building suspense?",
    "Now that’s what I call an aggressive warning shot!",
];

const ZERO_DAMAGE_COMMENTARY: [&str; 51] = [
    "All whilst looking very cute whilst doing so!",
    "Tickling the target vigorously in the process!",
    "Dealing mostly emotional damage... to themselves.",
    "It was a valiant effort, if nothing else.",
    "They made contact... with zero consequences!",
    "You could almost hear a ‘boop!’",
    "Impressively ineffective.",
    "Well, they tried. That’s what matters, right?",
    "A flurry of effort with absolutely no bite!",
    "Like punching a pillow with your eyes closed.",
    "They're gonna feel that... in their pride.",
    "Damage? Not even their hair got ruffled.",
    "More of a light breeze than an attack.",
    "That barely counted as a pat on the back.",
    "They might have annoyed their opponent. Maybe.",
    "At least they looked cool doing it. Sort of.",
    "That was... impressively harmless.",
    "An intense display of zero effectiveness!",
    "Their opponent is now slightly confused. Not hurt. Just confused.",
    "A demonstration of how not to hurt someone.",
    "They technically hit. Technically.",
    "It made contact—and that’s where the excitement ends.",
    "They left a mark! (An emotional one.)",
    "The spirit was willing, but the stats were weak.",
    "Hits delivered with all the force of a wet sponge.",
    "Even a feather would’ve done more.",
    "Their attacks have all the ferocity of a hug.",
    "At least they didn’t miss this time?",
    "You could almost hear the opponent laugh.",
    "It connected. It just... didn't matter.",
    "I think that attack healed their opponent’s confidence.",
    "Sometimes it’s the gesture that counts.",
    "They’ve won the award for Most Gentle Barrage.",
    "An attack so soft, it could be sold as a pillow.",
    "They’re really good at not hurting anything!",
    "Fierce energy, completely wasted.",
    "Even the dust didn't move.",
    "That was basically a massage.",
    "Harmless and oddly soothing.",
    "The target feels refreshed, actually.",
    "It did literally zero and metaphorical less.",
    "Not a scratch. Not a scare. Not a clue.",
    "They hit like a butterfly... that’s taking a nap.",
    "An audible ‘plink’ was heard. That’s it.",
    "Tried their best. Opponent didn’t notice.",
    "Even the move’s name was stronger than the result.",
    "Impact level: pillow fight.",
    "The Pokémon is now eligible to be a pacifist monk.",
    "On the upside, it was a perfect warm-up swing.",
    "If disappointment was damage, they'd be KO'd.",
    "Somewhere, a stat sheet is crying.",
];

const SINGLE_HIT_COMMENTARY: [&str; 51] = [
    "Well... one is better than none, right?",
    "Guess they just wanted to test the waters.",
    "Started strong, ended immediately.",
    "Came in like a wrecking ball... and left like a whisper.",
    "One lonely slap in a sea of missed chances.",
    "The most polite multi-attack I’ve ever seen.",
    "They brought a combo and used exactly 2% of it.",
    "One hit wonder, baby!",
    "They meant to do that. Probably.",
    "It’s called pacing. Very... slow pacing.",
    "All that build-up for a single tap.",
    "Their opponent is mildly inconvenienced.",
    "Like showing up to a buffet and eating one crouton.",
    "Talk about underachieving!",
    "They forgot the rest of the move existed.",
    "Just a teaser for what could’ve been.",
    "Their follow-through fell through.",
    "A thrilling solo performance in a supposed ensemble.",
    "One-hit combo! Technically still a combo!",
    "It’s not quantity, it’s... never mind.",
    "They did just enough to not be impressive.",
    "Blink and you missed it—no really, that was it.",
    "You call that a multi-hit?",
    "Putting the 'mini' in mini-barrage.",
    "It was supposed to be a flurry... not a flick.",
    "If hesitation were a strategy, they'd be champion.",
    "Hit once. Called it a day.",
    "Just a little sample of disappointment.",
    "They committed to the bare minimum.",
    "They started a combo and rage-quit halfway.",
    "That attack had performance issues.",
    "Even their Pokémon looked confused afterward.",
    "They brought a six-shooter and fired once.",
    "Like bringing fireworks and lighting one sparkler.",
    "That's one way to conserve energy!",
    "A minimalist approach to combat.",
    "Might as well have waved.",
    "They showed promise. Then revoked it.",
    "Their multi-attack needed a nap after the first hit.",
    "Dramatic pause... that never ended.",
    "One punch! And... existential crisis.",
    "If this were golf, they'd be winning.",
    "A bold one-hit strategy for a multi-hit move.",
    "One hit, infinite regret.",
    "They skipped the rest for suspense.",
    "Tried to combo, remembered they left the oven on.",
    "That was a preview, not a performance.",
    "The rest of the hits are on vacation.",
    "Tactical underdelivery.",
    "The first hit was lonely.",
    "A whisper of a combo. A hint of effort.",
];

#[cfg(test)]
mod tests {
    use super::*;
    use backend::rolls::dice::{DiceQuery, RollResult};
    use backend::rolls::successive_action::AccuracyRoll;

    fn d6(values: Vec<u8>) -> RollResult {
        DiceQuery::new(Some(values.len() as u8), None, None, None).evaluate(values)
    }

    #[test]
    fn renders_zero_damage() {
        let request = ActionRequest {
            kind: ActionKind::Double,
            accuracy_dice: 1,
            damage_dice: 1,
            accuracy_reduction: 0,
            accuracy_reduction_per_roll: 1,
            damage_change_per_roll: 0,
            crit_die_count: DEFAULT_CRIT_DIE_COUNT,
        };
        let action = Action {
            accuracy_rolls: vec![AccuracyRoll {
                required: 1,
                result: d6(vec![4]),
            }],
            damage_rolls: vec![d6(vec![2])],
        };

        assert_eq!(
            "### Double Action roll.\nParameters: Accuracy dies: 1 | Required Accuracy: 1+1 per success | Damage dies: 1\n\
             ### Accuracy rolls:\n\
             **Roll #1**: 1d6 — **4** – **1** Success. (1 needed)\n\
             **Succeeding once!** *Oh no*\n\
             ### Damage rolls:\n\
             **Roll #1**: 1d6 — 2 – **0** Successes... \n\n\
             **Hitting the target once!** *Oh no*",
            render_action(&request, &action, |_| "Oh no")
        );
    }
}
