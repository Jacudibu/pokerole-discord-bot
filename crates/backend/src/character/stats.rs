//! The stats of a character and the points which have been spent on them.
//! The limits of the species are passed in, so none of this depends on the game data.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatKind {
    Combat,
    Social,
}

impl StatKind {
    pub fn stats(self) -> [Stat; 5] {
        match self {
            StatKind::Combat => Stat::COMBAT,
            StatKind::Social => Stat::SOCIAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Strength,
    Dexterity,
    Vitality,
    Special,
    Insight,
    Tough,
    Cool,
    Beauty,
    Cute,
    Clever,
}

impl Stat {
    pub const COMBAT: [Stat; 5] = [
        Stat::Strength,
        Stat::Dexterity,
        Stat::Vitality,
        Stat::Special,
        Stat::Insight,
    ];
    pub const SOCIAL: [Stat; 5] = [
        Stat::Tough,
        Stat::Cool,
        Stat::Beauty,
        Stat::Cute,
        Stat::Clever,
    ];

    pub fn kind(self) -> StatKind {
        match self {
            Stat::Strength | Stat::Dexterity | Stat::Vitality | Stat::Special | Stat::Insight => {
                StatKind::Combat
            }
            Stat::Tough | Stat::Cool | Stat::Beauty | Stat::Cute | Stat::Clever => StatKind::Social,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Stat::Strength => "Strength",
            Stat::Dexterity => "Dexterity",
            Stat::Vitality => "Vitality",
            Stat::Special => "Special",
            Stat::Insight => "Insight",
            Stat::Tough => "Tough",
            Stat::Cool => "Cool",
            Stat::Beauty => "Beauty",
            Stat::Cute => "Cute",
            Stat::Clever => "Clever",
        }
    }

    /// Where the stat is stored inside a [StatBlock].
    fn slot(self) -> usize {
        match self {
            Stat::Strength | Stat::Tough => 0,
            Stat::Dexterity | Stat::Cool => 1,
            Stat::Vitality | Stat::Beauty => 2,
            Stat::Special | Stat::Cute => 3,
            Stat::Insight | Stat::Clever => 4,
        }
    }
}

impl fmt::Display for Stat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The lowest and highest value of a stat before it gets limit broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatLimits {
    pub min: i64,
    pub max: i64,
}

impl StatLimits {
    /// Social stats don't depend on the species.
    pub const SOCIAL: StatLimits = StatLimits { min: 1, max: 5 };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatValue {
    /// The value while editing.
    pub edited: i64,
    /// The value which is currently set on the character.
    pub set: i64,
    pub limits: StatLimits,
}

impl StatValue {
    pub fn invested_points(&self) -> i64 {
        self.edited - self.limits.min
    }

    pub fn limit_breaks(&self) -> i64 {
        (self.edited - self.limits.max).max(0)
    }

    pub fn is_at_or_above_max(&self) -> bool {
        self.edited >= self.limits.max
    }
}

/// Either the five combat or the five social stats of a character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatBlock {
    pub kind: StatKind,
    values: [StatValue; 5],
}

impl StatBlock {
    /// The values are in the order of [Stat::COMBAT] or [Stat::SOCIAL].
    pub fn new(kind: StatKind, values: [StatValue; 5]) -> Self {
        Self { kind, values }
    }

    /// Only meaningful for stats of the same kind as the block.
    pub fn get(&self, stat: Stat) -> &StatValue {
        debug_assert_eq!(self.kind, stat.kind());
        &self.values[stat.slot()]
    }

    pub fn limit_breaks(&self) -> i64 {
        self.values.iter().map(StatValue::limit_breaks).sum()
    }

    /// Every limit break costs one more point than the one before it.
    pub fn invested_points(&self) -> i64 {
        let limit_breaks = self.limit_breaks();
        let limit_break_points = limit_breaks * (limit_breaks + 1) / 2;
        limit_break_points
            + self
                .values
                .iter()
                .map(StatValue::invested_points)
                .sum::<i64>()
    }

    pub fn is_any_at_or_above_max(&self) -> bool {
        self.values.iter().any(StatValue::is_at_or_above_max)
    }

    /// Editing only ever adds points, so this means the character changed while it was edited.
    pub fn is_any_below_set(&self) -> bool {
        self.values.iter().any(|stat| stat.edited < stat.set)
    }
}

pub fn available_combat_points(level: i64) -> i64 {
    level + 3
}

/// Social points depend on the Mystery Dungeon rank, which depends on the level.
pub fn available_social_points(level: i64) -> i64 {
    match level {
        i64::MIN..=1 => 4,
        2..=3 => 6,
        4..=7 => 8,
        8..=15 => 10,
        _ => 12,
    }
}

/// What the next limit break costs, given the number of limit breaks done already.
pub fn limit_break_cost(limit_breaks: i64) -> i64 {
    2 + limit_breaks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::level::calculate_level_from_experience;

    const LIMITS: StatLimits = StatLimits { min: 2, max: 5 };

    fn value(edited: i64, set: i64) -> StatValue {
        StatValue {
            edited,
            set,
            limits: LIMITS,
        }
    }

    fn block(edited: [i64; 5], set: [i64; 5]) -> StatBlock {
        StatBlock::new(
            StatKind::Combat,
            std::array::from_fn(|i| value(edited[i], set[i])),
        )
    }

    #[test]
    fn invested_points_are_counted_from_the_species_minimum() {
        assert_eq!(0, block([2, 2, 2, 2, 2], [2, 2, 2, 2, 2]).invested_points());
        assert_eq!(7, block([3, 4, 2, 5, 3], [2, 2, 2, 2, 2]).invested_points());
    }

    #[test]
    fn limit_breaks_cost_one_more_point_each() {
        // 6 is one limit break: 4 points above the minimum, plus one extra for the break.
        let one = block([6, 2, 2, 2, 2], [2, 2, 2, 2, 2]);
        assert_eq!(1, one.limit_breaks());
        assert_eq!(4 + 1, one.invested_points());

        // Two limit breaks in total, even when spread over stats: 1 + 2 extra points.
        let two = block([6, 6, 2, 2, 2], [2, 2, 2, 2, 2]);
        assert_eq!(2, two.limit_breaks());
        assert_eq!(4 + 4 + 3, two.invested_points());
    }

    #[test]
    fn finds_stats_which_are_at_the_maximum() {
        assert!(!block([2, 3, 4, 2, 3], [2, 2, 2, 2, 2]).is_any_at_or_above_max());
        assert!(block([2, 3, 5, 2, 3], [2, 2, 2, 2, 2]).is_any_at_or_above_max());
    }

    #[test]
    fn finds_stats_below_the_set_value() {
        assert!(!block([3, 3, 2, 2, 2], [3, 2, 2, 2, 2]).is_any_below_set());
        assert!(block([2, 3, 2, 2, 2], [3, 2, 2, 2, 2]).is_any_below_set());
    }

    #[test]
    fn stats_are_found_in_their_block() {
        let social = StatBlock::new(
            StatKind::Social,
            std::array::from_fn(|i| StatValue {
                edited: i as i64 + 1,
                set: 1,
                limits: StatLimits::SOCIAL,
            }),
        );
        assert_eq!(1, social.get(Stat::Tough).edited);
        assert_eq!(5, social.get(Stat::Clever).edited);
        assert_eq!(StatKind::Social, Stat::Cute.kind());
        assert_eq!(StatKind::Combat, Stat::Insight.kind());
    }

    #[test]
    fn available_points_follow_level_and_rank() {
        assert_eq!(4, available_combat_points(1));
        assert_eq!(1, calculate_level_from_experience(0));
        assert_eq!(1, calculate_level_from_experience(99));
        assert_eq!(2, calculate_level_from_experience(100));

        let social: Vec<i64> = [1, 2, 3, 4, 7, 8, 15, 16, 100]
            .into_iter()
            .map(available_social_points)
            .collect();
        assert_eq!(vec![4, 6, 6, 8, 8, 10, 10, 12, 12], social);
    }

    #[test]
    fn limit_break_costs_grow() {
        assert_eq!(2, limit_break_cost(0));
        assert_eq!(4, limit_break_cost(2));
    }
}
