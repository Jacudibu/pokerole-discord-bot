//! A single attack: an accuracy roll, followed by damage and status effects on a hit.

use crate::dice::{DiceQuery, RollResult};
use rand::Rng;

#[derive(Debug, Clone, Copy)]
pub struct AttackRequest {
    pub accuracy_dice: u8,
    pub damage_dice: u8,
    pub accuracy_reduction: u8,
    pub crit_die_count: u8,
    pub status_effect_dice: Option<u8>,
    pub second_status_effect_dice: Option<u8>,
}

impl AttackRequest {
    pub fn required_accuracy(&self) -> u8 {
        self.accuracy_reduction.saturating_add(1)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Attack {
    pub accuracy: RollResult,
    /// None if the attack missed.
    pub hit: Option<Hit>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    /// None if there are no damage dice.
    pub damage: Option<RollResult>,
    pub status_effect: Option<RollResult>,
    pub second_status_effect: Option<RollResult>,
}

/// The attack cannot succeed, no matter what is rolled.
#[derive(Debug, PartialEq, Eq)]
pub struct NotEnoughAccuracyDice;

pub fn attack(
    request: &AttackRequest,
    rng: &mut impl Rng,
) -> Result<Attack, NotEnoughAccuracyDice> {
    resolve(request, |query| query.roll(rng))
}

/// Decides which dice get rolled. `roll` provides their results.
fn resolve(
    request: &AttackRequest,
    mut roll: impl FnMut(DiceQuery) -> RollResult,
) -> Result<Attack, NotEnoughAccuracyDice> {
    if request.required_accuracy() > request.accuracy_dice {
        return Err(NotEnoughAccuracyDice);
    }

    let accuracy = roll(DiceQuery::new(
        Some(request.accuracy_dice),
        None,
        None,
        Some(request.crit_die_count),
    ));

    if request.required_accuracy() > accuracy.success_count {
        return Ok(Attack {
            accuracy,
            hit: None,
        });
    }

    let mut roll_d6 = |amount| roll(DiceQuery::new(Some(amount), None, None, None));
    let damage = Some(request.damage_dice)
        .filter(|&amount| amount > 0)
        .map(&mut roll_d6);
    let status_effect = request.status_effect_dice.map(&mut roll_d6);
    let second_status_effect = request.second_status_effect_dice.map(&mut roll_d6);

    Ok(Attack {
        accuracy,
        hit: Some(Hit {
            damage,
            status_effect,
            second_status_effect,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> AttackRequest {
        AttackRequest {
            accuracy_dice: 3,
            damage_dice: 2,
            accuracy_reduction: 1,
            crit_die_count: 3,
            status_effect_dice: Some(1),
            second_status_effect_dice: None,
        }
    }

    /// Every die shows `value`.
    fn all(value: u8) -> impl FnMut(DiceQuery) -> RollResult {
        move |query| query.evaluate(vec![value; usize::from(query.amount)])
    }

    #[test]
    fn rejects_attacks_which_cannot_succeed() {
        let request = AttackRequest {
            accuracy_reduction: 3,
            ..request()
        };

        assert_eq!(Err(NotEnoughAccuracyDice), resolve(&request, all(6)));
    }

    #[test]
    fn rolls_when_every_accuracy_die_is_required() {
        let request = AttackRequest {
            accuracy_reduction: 2,
            ..request()
        };

        assert!(resolve(&request, all(6)).unwrap().hit.is_some());
    }

    #[test]
    fn rolls_nothing_else_after_a_miss() {
        let attack = resolve(&request(), all(1)).unwrap();

        assert_eq!(None, attack.hit);
    }

    #[test]
    fn rolls_damage_and_status_effects_on_a_hit() {
        let attack = resolve(&request(), all(6)).unwrap();
        assert!(attack.accuracy.is_critical_hit);

        let hit = attack.hit.unwrap();
        assert_eq!(2, hit.damage.unwrap().values.len());
        assert_eq!(1, hit.status_effect.unwrap().values.len());
        assert_eq!(None, hit.second_status_effect);
    }

    #[test]
    fn skips_damage_without_damage_dice() {
        let request = AttackRequest {
            damage_dice: 0,
            ..request()
        };

        assert_eq!(None, resolve(&request, all(6)).unwrap().hit.unwrap().damage);
    }

    #[test]
    fn rolls_with_an_rng() {
        let attack = attack(&request(), &mut rand::rng()).unwrap();

        assert_eq!(3, attack.accuracy.values.len());
    }
}
