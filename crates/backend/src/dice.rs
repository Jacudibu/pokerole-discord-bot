//! Dice rolls. Randomness is injected, and everything derived from the die values is pure.

use rand::{Rng, RngExt};
use std::fmt;

pub const DEFAULT_CRIT_DIE_COUNT: u8 = 3;
const MIN_SIDES: u8 = 2;
const MAX_SIDES: u8 = 100;
const MAX_DICE: u8 = 100;
/// A die showing more than this is a success.
const FAIL_THRESHOLD: u8 = 3;
const CRIT: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceQuery {
    pub amount: u8,
    pub sides: u8,
    pub flat_addition: u8,
    /// None means this roll cannot crit.
    pub crit_die_count: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollResult {
    pub query: DiceQuery,
    pub values: Vec<u8>,
    pub total: u32,
    pub success_count: u8,
    pub is_critical_hit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseQueryError {
    Unparseable,
    TooFewSides,
}

impl fmt::Display for ParseQueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseQueryError::Unparseable => f.write_str("Unable to parse query."),
            ParseQueryError::TooFewSides => f.write_str("Dice need at least 2 sides."),
        }
    }
}

impl std::error::Error for ParseQueryError {}

impl DiceQuery {
    pub fn new(
        amount: Option<u8>,
        sides: Option<u8>,
        flat_addition: Option<u8>,
        crit_die_count: Option<u8>,
    ) -> Self {
        DiceQuery {
            amount: amount.unwrap_or(1).min(MAX_DICE),
            sides: sides.unwrap_or(6).clamp(MIN_SIDES, MAX_SIDES),
            flat_addition: flat_addition.unwrap_or(0),
            crit_die_count,
        }
    }

    pub fn roll(&self, rng: &mut impl Rng) -> RollResult {
        let values = (0..self.amount)
            .map(|_| rng.random_range(1..=self.sides))
            .collect();

        self.evaluate(values)
    }

    /// Works out the result for the given die values.
    pub fn evaluate(&self, values: Vec<u8>) -> RollResult {
        let total =
            u32::from(self.flat_addition) + values.iter().map(|&x| u32::from(x)).sum::<u32>();
        let success_count = values.iter().filter(|&&x| x > FAIL_THRESHOLD).count() as u8;
        let crit_dice = values.iter().filter(|&&x| x == CRIT).count();

        // Only plain d6 rolls can crit.
        let is_critical_hit = self.sides == 6
            && self.flat_addition == 0
            && self
                .crit_die_count
                .is_some_and(|required| crit_dice >= usize::from(required));

        RollResult {
            query: *self,
            values,
            total,
            success_count,
            is_critical_hit,
        }
    }
}

/// Parses queries such as `1d6+4`. A single number is an amount of d6.
pub fn parse_query(query: &str) -> Result<DiceQuery, ParseQueryError> {
    let parse = |text: &str| text.parse::<u8>().map_err(|_| ParseQueryError::Unparseable);

    let (dice, flat_addition) = match query.split('+').collect::<Vec<_>>()[..] {
        [dice] => (dice, None),
        [dice, flat_addition] => (dice, Some(parse(flat_addition)?)),
        _ => return Err(ParseQueryError::Unparseable),
    };

    let (amount, sides) = match dice.split('d').collect::<Vec<_>>()[..] {
        [amount, sides] => (parse(amount)?, parse(sides)?),
        _ => (parse(dice)?, 6),
    };

    if sides < MIN_SIDES {
        return Err(ParseQueryError::TooFewSides);
    }

    Ok(DiceQuery::new(
        Some(amount),
        Some(sides),
        flat_addition,
        Some(DEFAULT_CRIT_DIE_COUNT),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(amount: u8, sides: u8, flat_addition: u8) -> DiceQuery {
        DiceQuery::new(
            Some(amount),
            Some(sides),
            Some(flat_addition),
            Some(DEFAULT_CRIT_DIE_COUNT),
        )
    }

    #[test]
    fn parses_valid_queries() {
        assert_eq!(Ok(query(2, 8, 0)), parse_query("2d8"));
        assert_eq!(Ok(query(1, 6, 4)), parse_query("1d6+4"));
        assert_eq!(Ok(query(5, 6, 0)), parse_query("5"));
        assert_eq!(Ok(query(5, 6, 2)), parse_query("5+2"));
        assert_eq!(Ok(query(100, 100, 0)), parse_query("200d200"));
    }

    #[test]
    fn rejects_unparseable_queries() {
        for input in ["", "d6", "+5", "1d6+", "1d6+1+1", "1d6d6", "1d6-1", "300d6"] {
            assert_eq!(
                Err(ParseQueryError::Unparseable),
                parse_query(input),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_dice_with_less_than_two_sides() {
        for input in ["1d0", "1d1", "1d0+5"] {
            assert_eq!(
                Err(ParseQueryError::TooFewSides),
                parse_query(input),
                "{input}"
            );
        }
    }

    #[test]
    fn counts_successes_and_total() {
        let result = query(4, 6, 2).evaluate(vec![1, 3, 4, 6]);

        assert_eq!(16, result.total);
        assert_eq!(2, result.success_count);
    }

    #[test]
    fn crits_with_enough_sixes() {
        assert!(query(3, 6, 0).evaluate(vec![6, 6, 6]).is_critical_hit);
        assert!(!query(3, 6, 0).evaluate(vec![6, 6, 5]).is_critical_hit);
    }

    #[test]
    fn only_plain_d6_rolls_crit() {
        assert!(!query(3, 6, 1).evaluate(vec![6, 6, 6]).is_critical_hit);
        assert!(!query(3, 8, 0).evaluate(vec![6, 6, 6]).is_critical_hit);

        let no_crit = DiceQuery::new(Some(3), None, None, None);
        assert!(!no_crit.evaluate(vec![6, 6, 6]).is_critical_hit);
    }

    #[test]
    fn rolls_the_requested_dice() {
        let result = query(100, 4, 0).roll(&mut rand::rng());

        assert_eq!(100, result.values.len());
        assert!(result.values.iter().all(|x| (1..=4).contains(x)));
    }
}
