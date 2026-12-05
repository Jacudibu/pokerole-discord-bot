use crate::commands::roll_rendering::{
    append_crit_stat_if_changed, pick_random, render_inline, render_status_effects,
    reply_instant_miss,
};
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::rolls::area_attack::{self, AreaAttack};
use backend::rolls::attack::{AttackRequest, NotEnoughAccuracyDice};
use backend::rolls::dice::DEFAULT_CRIT_DIE_COUNT;
use backend::rolls::targets::split_csv;

/// Roll multiple dice to quickly get the results for area attacks.
#[poise::command(slash_command)]
#[allow(clippy::too_many_arguments)]
pub async fn area_attack_roll(
    ctx: PoiseContext<'_>,
    #[description = "How many accuracy dies should be rolled?"]
    #[min = 1_u8]
    #[max = 40_u8]
    accuracy_dies: u8,
    #[description = "How many damage dies should be rolled?"]
    #[min = 0_i8]
    #[max = 80_i8]
    damage_dies: i8,
    #[description = "A comma,separated,list of names for your targets. We can do up to 20 at once!"]
    targets: String,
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
    #[description = "Set to true to enable random target selection. Off by default."]
    randomize_order: Option<bool>,
) -> Result<(), Error> {
    let request = AttackRequest {
        accuracy_dice: accuracy_dies,
        damage_dice: u8::try_from(damage_dies).unwrap_or(0),
        accuracy_reduction: accuracy_reduction.unwrap_or(0),
        crit_die_count: crit_6_count.unwrap_or(DEFAULT_CRIT_DIE_COUNT),
        status_effect_dice: status_effect_dies,
        second_status_effect_dice: status_effect_dies_2,
    };
    let randomize_order = randomize_order.unwrap_or(false);

    // The rng must be dropped before the next await.
    let result = area_attack::area_attack(
        &request,
        split_csv(&targets),
        randomize_order,
        &mut rand::rng(),
    );
    let attack = match result {
        Ok(attack) => attack,
        Err(NotEnoughAccuracyDice) => {
            return reply_instant_miss(ctx, render_header(&request, randomize_order)).await;
        }
    };
    let message = render_area_attack(&request, randomize_order, &attack, pick_random);

    ctx.defer().await?;
    for message in split_long_messages(message) {
        ctx.reply(message).await?;
    }
    Ok(())
}

fn render_header(request: &AttackRequest, randomize_order: bool) -> String {
    let mut message = format!(
        "### Area Attack roll.\nParameters: Accuracy dies: {} | Required Accuracy: {} | Damage dies: {}",
        request.accuracy_dice,
        request.required_accuracy(),
        request.damage_dice
    );
    append_crit_stat_if_changed(&mut message, request.crit_die_count);
    if !randomize_order {
        message.push_str(" | target randomization disabled");
    }
    message.push_str("\n\n");
    message
}

fn render_area_attack(
    request: &AttackRequest,
    randomize_order: bool,
    attack: &AreaAttack,
    mut commentary: impl FnMut(&'static [&'static str]) -> &'static str,
) -> String {
    let mut message = render_header(request, randomize_order);
    message.push_str(&format!(
        "**Accuracy roll**: {} ({} needed)\n",
        render_inline(&attack.accuracy),
        request.required_accuracy()
    ));

    let Some(hits) = &attack.hits else {
        message.push_str(&format!("*{}*\n", commentary(&COMPLETE_MISS_COMMENTARY)));
        return message;
    };

    if randomize_order {
        let text = commentary(&RANDOM_TARGET_ORDER_COMMENTARY);
        message.push_str(&format!("*{text}*\n"));
    }
    message.push('\n');

    for (index, target) in hits.targets.iter().enumerate() {
        message.push_str(&format!("**Targeting {}!**\n", target.target));

        if let Some(damage) = &target.hit.damage {
            let maybe_crit = if index == 0 && attack.accuracy.is_critical_hit {
                "(+CRIT)"
            } else {
                ""
            };
            message.push_str(&format!(
                "> **Damage roll**: {} {maybe_crit}\n",
                render_inline(damage)
            ));
        }

        message.push_str(&render_status_effects(&target.hit, "> "));
    }

    if hits.out_of_damage_dice {
        let text = commentary(&OUT_OF_DAMAGE_DICE_COMMENTARY);
        message.push_str(&format!("**Out of damage dice!**\n*{text}*\n"));
    }

    message
}

const COMPLETE_MISS_COMMENTARY: [&str; 52] = [
    "Congratulations! You've just created a minor natural disaster — for fun!",
    "All that for nothing.",
    "That looked expensive... and pointless.",
    "A dramatic display of failure.",
    "Big move. Zero impact.",
    "They went all-in and got absolutely nothing.",
    "So much noise, so little result.",
    "It hit no one, but it sure looked cool!",
    "They just emptied the clip into the void.",
    "The only thing affected was the vibe.",
    "An impressive effort to scare the air molecules.",
    "That was basically a special effects test.",
    "They announced their presence. And nothing else.",
    "The opponents remain entirely unbothered.",
    "A bold move to miss everyone.",
    "An overcommitment to the art of missing.",
    "The arena's ears are ringing. That’s about it.",
    "They must’ve been aiming for future enemies.",
    "Who needs accuracy when you have spectacle?",
    "That was a cinematic failure.",
    "I think they just wanted attention.",
    "A big swing at absolutely no one.",
    "They activated a light show — not an attack.",
    "Did they mean to hit anyone, or...?",
    "A very convincing threat. Not much else.",
    "Spectacular. Useless. Memorable.",
    "The enemies dodged. Or maybe just stood still.",
    "Their intimidation stat is high. Their accuracy? Not so much.",
    "A full-power group miss!",
    "You could feel the effort. Just not the results.",
    "They really committed to disappointing everyone equally.",
    "A great way to clear the air... and nothing else.",
    "Not a single soul was touched.",
    "They missed so hard it looped back to impressive.",
    "That was like shouting in a crowd — dramatic, but ineffective.",
    "An inspired attempt to hit everything... except the targets.",
    "It echoed across the field... but that's all.",
    "Somewhere, a coach is rethinking their life choices.",
    "A masterclass in wasted potential.",
    "If the goal was to create suspense, mission accomplished.",
    "A full-area threat with none of the consequences.",
    "That move was heard around the world — and dodged by all of it.",
    "The power was real. The accuracy was theoretical.",
    "It felt important. It wasn’t.",
    "They just gave a TED Talk in the middle of a battle.",
    "A wide miss for wide audiences.",
    "Their opponents didn't even flinch.",
    "All that buildup... for that?",
    "They attacked the concept of enemies, not the actual ones.",
    "It’s hard to miss that much. Truly.",
    "The effort was massive. The failure was larger.",
    "Impressive in size. Legendary in futility.",
];

const RANDOM_TARGET_ORDER_COMMENTARY: [&str; 153] = [
    "Let’s find out who gets hit first — completely fair, totally random!",
    "Spinning the wheel of unfortunate priorities...",
    "Which poor soul goes first? Only fate knows!",
    "Time to shuffle the order of doom!",
    "No favorites here — the attack order is up to chance!",
    "Deciding who eats the first hit... randomly!",
    "Let’s randomize the pain delivery route!",
    "Who gets clobbered first? Let’s ask the dice.",
    "Distributing damage in random order — equal opportunity chaos!",
    "Rolling to see who gets unlucky first...",
    "It’s not personal — just randomized!",
    "We’ll let fate choose the lucky first victim!",
    "The attack queue is getting shuffled!",
    "It’s like a lottery... but with more bruising.",
    "Let’s spin the pain wheel and see where it lands first!",
    "No bias here — just good old chaos ordering.",
    "Pulling names from the hat of suffering...",
    "Deciding the order of regret!",
    "Shuffling the hit list...",
    "Time to deal damage... randomly and democratically!",
    "The RNG will now choose who gets whacked first!",
    "Prioritizing targets? Nah, we let fate do that.",
    "Rearranging targets like a deck of doom!",
    "Starting a fair and balanced beatdown... in random order!",
    "Which target gets the honor of being first? Let’s find out!",
    "Rolling for hit order — place your bets!",
    "Target order: determined by pure chaos!",
    "Nobody’s safe — but someone’s going first!",
    "Launching attack... with shuffled priorities!",
    "Time to deal damage, randomized for flavor!",
    "Target priority? Never heard of it!",
    "Lining up the targets... badly and randomly.",
    "It’s time for the damage lottery!",
    "Someone’s gotta go first. Let’s make it random!",
    "Eeny, meeny, miny — chaos.",
    "Randomizing the victim queue!",
    "Serving up damage — order chosen by dice gods.",
    "The hit parade begins… in random order!",
    "It’s a mystery who goes down first!",
    "Hope someone packed insurance — order’s out of our hands!",
    "Let’s pick the unlucky lead-off target!",
    "Damage roulette begins now!",
    "Which target gets the spotlight first? Let’s ask chance.",
    "The attack’s coming... just not sure who gets it first!",
    "We let the dice pick who gets regret first!",
    "Organizing pain... with maximum disorder.",
    "Time to roll for first target!",
    "It’s chaos o’clock — let’s decide the strike order!",
    "There is no plan. Only target shuffling.",
    "Let the drama of random targeting begin!",
    "No tactics. Just vibes.",
    "Reordering targets by the power of shrug!",
    "Rolling initiative, but for suffering!",
    "Someone has to go first. RNG will decide their fate.",
    "Time to put these targets in random firing order!",
    "Step right up — who wants to be unlucky today?",
    "Damage is coming — we just don’t know where it starts.",
    "No strategy here. Just pure chaos sequencing!",
    "The hit list is now being randomized...",
    "Choosing a victim sequence... the chaotic way!",
    "Don’t take it personally. The dice just hate you.",
    "We’re going to let fate figure out the first casualty.",
    "Fate is loading the damage queue...",
    "It’s time to let luck be the tactician!",
    "Spinning the order wheel of misfortune!",
    "Let’s roll for regret sequencing!",
    "Hope you weren’t expecting fairness in order!",
    "Determining strike order with scientific randomness!",
    "Let’s get the randomness rolling — literally!",
    "Who gets hit first? Not even I know!",
    "Hold tight — we’re shuffling the target deck!",
    "This will be completely impartial chaos. Promise!",
    "Prioritizing targets? That’s so last turn.",
    "The damage train is leaving — who’s the first stop?",
    "No one’s safe, but someone’s first. Let’s find out!",
    "We asked a coin, a die, and a squirrel. Consensus reached!",
    "The strike order is now chaos-certified!",
    "Rolling dice to see who regrets their life choices first...",
    "The RNG wheel spins! Screaming optional!",
    "And now... a completely irresponsible order of destruction!",
    "We’ll be attacking in absolutely no logical order!",
    "No strategy here — just vibes and mild chaos.",
    "And the first sacrifice shall be... decided randomly!",
    "Time to find out who annoyed the universe the most.",
    "Step right up for your randomized whacking!",
    "Someone’s about to get hit first — and it might be personal!",
    "It’s like a raffle, but the prize is pain!",
    "We asked the dice who should suffer first. The dice were cruel.",
    "Starting the attack sequence... in comedy mode!",
    "Hope someone brought a helmet — this is pure improv!",
    "Attack order? Never heard of her.",
    "Let’s put targets in random order — for dramatic tension!",
    "Picking a victim at random, like a badly managed game show!",
    "Who gets hit first? Spin the Wheel of Misfortune™!",
    "Just a moment — the chaos monkeys are deciding...",
    "Prioritizing by who looked at us funny.",
    "Tossing names into a blender and seeing who gets puree'd first!",
    "Initiating random violence... now!",
    "Throwing darts at the target list again!",
    "Hold on, consulting a crystal ball and some dice.",
    "Who goes first? It’s whoever the dice hate today!",
    "Performing randomized target acquisition. Science!",
    "Shuffling targets like a very angry DJ.",
    "You get a hit! You get a hit! But who gets it first?",
    "Initiating completely fair and mildly cursed hit order!",
    "Organizing pain distribution alphabetically! Just kidding — RANDOM!",
    "And now… a surprise attack order, courtesy of our gremlin intern!",
    "Unleashing chaos. Gently. One target at a time.",
    "Let’s see who RNG woke up cranky about!",
    "Starting the attack with a random act of hostility.",
    "Time to disappoint someone specifically... by chance!",
    "Deciding attack order by pulling names out of a suspicious hat.",
    "Sorting targets based on who tripped last turn.",
    "Spin the wheel! Win a concussion!",
    "Starting the pain parade with a random guest of honor!",
    "It’s time to play: Who Gets Hit First?",
    "The first lucky victim is being selected now!",
    "RNG, shuffle these souls like a bad playlist!",
    "And the chaos gods said... this one dies first!",
    "Commencing randomized smacking sequence!",
    "Assigning first place in the hurt line!",
    "The order of destruction is... drumroll of doom...",
    "Our target queue is being generated by trained raccoons.",
    "Drawing straws for first blood!",
    "Distributing damage via a lottery no one wanted to enter.",
    "Let’s pick someone to regret existing — completely at random!",
    "Target order determined by throwing darts blindfolded.",
    "Hold onto your hit points, we’re choosing randomly!",
    "Selecting the first target with a blindfold and a grudge!",
    "Let fate decide who goes down slightly faster!",
    "Who’s up first in the suffering queue? Let’s find out!",
    "Somebody’s about to be first on the punch list!",
    "Our sorting hat is just a dice in a trench coat.",
    "Brace yourself — chaos is making decisions now.",
    "Attack order courtesy of 'Spinny the RNG Goblin'!",
    "Choosing targets with maximum confusion — on purpose!",
    "Who gets hit first? We let the hamster in charge of RNG decide!",
    "It’s random, it’s chaotic, it’s deeply concerning!",
    "Let’s roll some dice and ruin someone’s day — efficiently!",
    "Selecting the unlucky first target… doom pending.",
    "First target? Whichever one flinched first!",
    "Attack sequence determined by imaginary astrology!",
    "Your order of suffering is now being randomized.",
    "Placing bets on who gets walloped first!",
    "We asked RNG to be gentle. RNG declined.",
    "Opening the buffet of pain — who’s first in line?",
    "Queueing up targets in a totally nonsensical order!",
    "Today’s pain is brought to you by random.org!",
    "And the RNG says: you!",
    "We let fate handle the hard choices. Bad idea, really.",
    "Initiating the tactical dartboard method!",
    "Let’s deal damage the lazy, chaotic way!",
    "It's attack time — let’s go full random feral mode!",
];

const OUT_OF_DAMAGE_DICE_COMMENTARY: [&str; 52] = [
    "Ran out of steam halfway through the smackdown!",
    "And just like that... the move gave up.",
    "Somehow forgot to pack enough pain for everyone.",
    "The move fizzled out like a budget fireworks show.",
    "Someone, somewhere, breathes a sigh of relief.",
    "Out of dice, out of damage, out of luck!",
    "The attack stopped politely after hitting a few folks.",
    "Guess they didn’t pay for the full AoE package.",
    "Ran out of damage halfway through the dramatic pose.",
    "They brought fists to seven targets. There were ten.",
    "Oops! All energy, no follow-through.",
    "The rest just stood there awkwardly — untouched!",
    "Some targets got lucky. Others got lazy coding.",
    "The attack got tired and went home.",
    "They were like 'nah, that's enough damage for today.'",
    "Too much ambition, not enough dice.",
    "Some targets were spared... by pure arithmetic!",
    "Only hit as many targets as they could count to.",
    "Momentum? Gone. Damage? Also gone.",
    "It started strong and ended... confused.",
    "The final targets were spared by technicality!",
    "The leftovers just looked around like, 'Was that it?'",
    "Damage budget blown halfway through!",
    "Got halfway through the rampage, then ran out of rage.",
    "And just like that, the violence stopped.",
    "Looks like someone needs to roll a bit harder next time.",
    "That’s what happens when you don’t pace yourself.",
    "The attack tripped on its own enthusiasm.",
    "Too many targets, not enough juice!",
    "RNG giveth, damage dice taketh away.",
    "Damage dice ran out like batteries in a remote.",
    "That move was 70% murder, 30% shrug.",
    "The back half of the battlefield just blinked in confusion.",
    "Ambition: 10 targets. Reality: 7 dice.",
    "Some were hit. Others just got popcorn.",
    "And the rest of the enemies? Not even winded.",
    "Ran out of oomph halfway through the boomph.",
    "Everyone else just flinched for no reason.",
    "It was a group attack! ...In theory.",
    "This is what happens when you overbook destruction.",
    "Guess the second wave of damage missed their flight.",
    "The move came, it saw, it kinda forgot the rest.",
    "Some got clobbered. Others just observed.",
    "They didn’t get hit — just slightly startled.",
    "A move so powerful... it gave up halfway.",
    "And the rest were spared by sheer technicality.",
    "Out of dice, out of spite.",
    "Turns out the AoE was more of a SoE — *Some* of Effect.",
    "Damage didn’t run out — it just got picky.",
    "What started as an area attack ended as a selective slap.",
    "Collateral damage was canceled due to low resources.",
    "The last few targets just got a light breeze.",
];

#[cfg(test)]
mod tests {
    use super::*;
    use backend::rolls::area_attack::{Hits, TargetHit};
    use backend::rolls::attack::Hit;
    use backend::rolls::dice::{DiceQuery, RollResult};

    fn d6(values: Vec<u8>) -> RollResult {
        DiceQuery::new(Some(values.len() as u8), None, None, None).evaluate(values)
    }

    #[test]
    fn renders_hits_until_out_of_damage_dice() {
        let request = AttackRequest {
            accuracy_dice: 1,
            damage_dice: 1,
            accuracy_reduction: 0,
            crit_die_count: DEFAULT_CRIT_DIE_COUNT,
            status_effect_dice: None,
            second_status_effect_dice: None,
        };
        let attack = AreaAttack {
            accuracy: d6(vec![4]),
            hits: Some(Hits {
                targets: vec![TargetHit {
                    target: "Ash".into(),
                    hit: Hit {
                        damage: Some(d6(vec![2])),
                        status_effect: None,
                        second_status_effect: None,
                    },
                }],
                out_of_damage_dice: true,
            }),
        };

        assert_eq!(
            "### Area Attack roll.\nParameters: Accuracy dies: 1 | Required Accuracy: 1 | Damage dies: 1 | target randomization disabled\n\n\
             **Accuracy roll**: 1d6 — **4** – **1** Success. (1 needed)\n\n\
             **Targeting Ash!**\n\
             > **Damage roll**: 1d6 — 2 – **0** Successes... \n\
             **Out of damage dice!**\n*Oh no*\n",
            render_area_attack(&request, false, &attack, |_| "Oh no")
        );
    }
}
