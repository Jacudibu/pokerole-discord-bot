//! Several accuracy rolls which get harder each time, followed by one damage roll per success.

use crate::rolls::attack::NotEnoughAccuracyDice;
use crate::rolls::dice::{DiceQuery, RollResult};
use rand::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// We roll as long as we don't fail.
    Successive,
    /// We always roll twice.
    Double,
    /// We always roll thrice.
    Triple,
}

impl ActionKind {
    pub fn default_accuracy_reduction_per_roll(self) -> u8 {
        match self {
            ActionKind::Successive => 2,
            ActionKind::Double | ActionKind::Triple => 1,
        }
    }

    fn maximum_rolls(self) -> usize {
        match self {
            ActionKind::Successive => usize::MAX,
            ActionKind::Double => 2,
            ActionKind::Triple => 3,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ActionRequest {
    pub kind: ActionKind,
    pub accuracy_dice: u8,
    pub damage_dice: u8,
    pub accuracy_reduction: u8,
    pub accuracy_reduction_per_roll: u8,
    pub damage_change_per_roll: i8,
    pub crit_die_count: u8,
}

impl ActionRequest {
    /// The successes needed for the first accuracy roll.
    pub fn required_accuracy(&self) -> u8 {
        self.accuracy_reduction.saturating_add(1)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Action {
    pub accuracy_rolls: Vec<AccuracyRoll>,
    /// One per successful accuracy roll, empty without damage dice.
    pub damage_rolls: Vec<RollResult>,
}

impl Action {
    pub fn hit_count(&self) -> usize {
        self.accuracy_rolls.iter().filter(|x| x.is_hit()).count()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct AccuracyRoll {
    pub required: u8,
    pub result: RollResult,
}

impl AccuracyRoll {
    pub fn is_hit(&self) -> bool {
        self.result.success_count >= self.required
    }
}

pub fn successive_action(
    request: &ActionRequest,
    rng: &mut impl Rng,
) -> Result<Action, NotEnoughAccuracyDice> {
    resolve(request, |query| query.roll(rng))
}

fn resolve(
    request: &ActionRequest,
    mut roll: impl FnMut(DiceQuery) -> RollResult,
) -> Result<Action, NotEnoughAccuracyDice> {
    let mut required = request.required_accuracy();
    if required > request.accuracy_dice {
        return Err(NotEnoughAccuracyDice);
    }

    let mut accuracy_rolls: Vec<AccuracyRoll> = Vec::new();
    while required <= request.accuracy_dice && accuracy_rolls.len() < request.kind.maximum_rolls() {
        // Only the first roll can crit.
        let crit_die_count = accuracy_rolls.is_empty().then_some(request.crit_die_count);
        let result = roll(DiceQuery::new(
            Some(request.accuracy_dice),
            None,
            None,
            crit_die_count,
        ));
        let accuracy_roll = AccuracyRoll { required, result };
        let failed = !accuracy_roll.is_hit();
        accuracy_rolls.push(accuracy_roll);

        if failed && request.kind == ActionKind::Successive {
            break;
        }
        required = required.saturating_add(request.accuracy_reduction_per_roll);
    }

    let mut action = Action {
        accuracy_rolls,
        damage_rolls: Vec::new(),
    };
    if request.damage_dice > 0 {
        let mut damage_dice = i16::from(request.damage_dice);
        for _ in 0..action.hit_count() {
            // A negative damage change can push the die count below zero.
            let amount = damage_dice.clamp(0, i16::from(u8::MAX)) as u8;
            action
                .damage_rolls
                .push(roll(DiceQuery::new(Some(amount), None, None, None)));
            damage_dice += i16::from(request.damage_change_per_roll);
        }
    }

    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(kind: ActionKind) -> ActionRequest {
        ActionRequest {
            kind,
            accuracy_dice: 5,
            damage_dice: 3,
            accuracy_reduction: 0,
            accuracy_reduction_per_roll: kind.default_accuracy_reduction_per_roll(),
            damage_change_per_roll: 0,
            crit_die_count: 3,
        }
    }

    /// Every die shows `value`.
    fn all(value: u8) -> impl FnMut(DiceQuery) -> RollResult {
        move |query| query.evaluate(vec![value; usize::from(query.amount)])
    }

    fn required(action: &Action) -> Vec<u8> {
        action.accuracy_rolls.iter().map(|x| x.required).collect()
    }

    #[test]
    fn successive_rolls_until_the_requirement_exceeds_the_dice() {
        let action = resolve(&request(ActionKind::Successive), all(6)).unwrap();

        assert_eq!(vec![1, 3, 5], required(&action));
        assert_eq!(3, action.damage_rolls.len());
    }

    #[test]
    fn successive_stops_after_a_miss() {
        let action = resolve(&request(ActionKind::Successive), all(1)).unwrap();

        assert_eq!(1, action.accuracy_rolls.len());
        assert_eq!(0, action.hit_count());
        assert!(action.damage_rolls.is_empty());
    }

    #[test]
    fn double_and_triple_keep_rolling_after_a_miss() {
        let double = resolve(&request(ActionKind::Double), all(1)).unwrap();
        let triple = resolve(&request(ActionKind::Triple), all(1)).unwrap();

        assert_eq!(vec![1, 2], required(&double));
        assert_eq!(vec![1, 2, 3], required(&triple));
    }

    #[test]
    fn rolls_when_every_accuracy_die_is_required() {
        let request = ActionRequest {
            accuracy_dice: 1,
            ..request(ActionKind::Successive)
        };

        assert_eq!(1, resolve(&request, all(6)).unwrap().hit_count());
    }

    #[test]
    fn rejects_actions_which_cannot_succeed() {
        let request = ActionRequest {
            accuracy_reduction: 5,
            ..request(ActionKind::Double)
        };

        assert_eq!(Err(NotEnoughAccuracyDice), resolve(&request, all(6)));
    }

    #[test]
    fn damage_dice_do_not_drop_below_zero() {
        let request = ActionRequest {
            damage_change_per_roll: -2,
            ..request(ActionKind::Triple)
        };

        let amounts: Vec<u8> = resolve(&request, all(6))
            .unwrap()
            .damage_rolls
            .iter()
            .map(|x| x.query.amount)
            .collect();

        assert_eq!(vec![3, 1, 0], amounts);
    }

    #[test]
    fn rolls_with_an_rng() {
        let action = successive_action(&request(ActionKind::Double), &mut rand::rng()).unwrap();

        assert_eq!(2, action.accuracy_rolls.len());
    }
}
