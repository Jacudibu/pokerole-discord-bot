//! One accuracy roll against several targets. Each target gets one damage die less than the last.

use crate::rolls::attack::{AttackRequest, Hit, NotEnoughAccuracyDice};
use crate::rolls::dice::{DiceQuery, RollResult};
use crate::rolls::targets;
use rand::Rng;

/// Randomizing the order also limits the amount of targets.
const MAX_RANDOMIZED_TARGETS: usize = 25;

#[derive(Debug, PartialEq, Eq)]
pub struct AreaAttack {
    pub accuracy: RollResult,
    /// None if the attack missed.
    pub hits: Option<Hits>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Hits {
    pub targets: Vec<TargetHit>,
    /// There were more targets than damage dice.
    pub out_of_damage_dice: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TargetHit {
    pub target: String,
    pub hit: Hit,
}

/// `request.damage_dice` are the damage dice against the first target.
pub fn area_attack(
    request: &AttackRequest,
    mut targets: Vec<String>,
    randomize_order: bool,
    rng: &mut impl Rng,
) -> Result<AreaAttack, NotEnoughAccuracyDice> {
    if randomize_order {
        targets = targets::pick_random(targets, MAX_RANDOMIZED_TARGETS, rng);
    }

    resolve(request, targets, |query| query.roll(rng))
}

fn resolve(
    request: &AttackRequest,
    targets: Vec<String>,
    mut roll: impl FnMut(DiceQuery) -> RollResult,
) -> Result<AreaAttack, NotEnoughAccuracyDice> {
    let accuracy = request.roll_accuracy(&mut roll)?;
    if accuracy.success_count < request.required_accuracy() {
        return Ok(AreaAttack {
            accuracy,
            hits: None,
        });
    }

    let mut hits = Hits {
        targets: Vec::new(),
        out_of_damage_dice: false,
    };
    let mut damage_dice = request.damage_dice;
    for target in targets {
        if damage_dice == 0 {
            hits.out_of_damage_dice = true;
            break;
        }

        let hit = request.roll_hit(damage_dice, &mut roll);
        hits.targets.push(TargetHit { target, hit });
        damage_dice -= 1;
    }

    Ok(AreaAttack {
        accuracy,
        hits: Some(hits),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(damage_dice: u8) -> AttackRequest {
        AttackRequest {
            accuracy_dice: 2,
            damage_dice,
            accuracy_reduction: 0,
            crit_die_count: 3,
            status_effect_dice: None,
            second_status_effect_dice: None,
        }
    }

    /// Every die shows `value`.
    fn all(value: u8) -> impl FnMut(DiceQuery) -> RollResult {
        move |query| query.evaluate(vec![value; usize::from(query.amount)])
    }

    fn targets() -> Vec<String> {
        targets::split_csv("a,b,c")
    }

    fn damage_dice(hits: &Hits) -> Vec<u8> {
        hits.targets
            .iter()
            .map(|x| x.hit.damage.as_ref().unwrap().query.amount)
            .collect()
    }

    #[test]
    fn hits_nothing_on_a_miss() {
        let result = resolve(&request(5), targets(), all(1)).unwrap();

        assert_eq!(None, result.hits);
    }

    #[test]
    fn removes_a_damage_die_per_target() {
        let hits = resolve(&request(5), targets(), all(6))
            .unwrap()
            .hits
            .unwrap();

        assert_eq!(vec![5, 4, 3], damage_dice(&hits));
        assert!(!hits.out_of_damage_dice);
    }

    #[test]
    fn stops_when_out_of_damage_dice() {
        let hits = resolve(&request(2), targets(), all(6))
            .unwrap()
            .hits
            .unwrap();

        assert_eq!(vec![2, 1], damage_dice(&hits));
        assert!(hits.out_of_damage_dice);
    }

    #[test]
    fn rolls_with_an_rng() {
        let result = area_attack(&request(2), targets(), true, &mut rand::rng()).unwrap();

        assert_eq!(2, result.accuracy.values.len());
    }
}
