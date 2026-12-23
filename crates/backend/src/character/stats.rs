//! The stats of a character and the points which have been spent on them.
//! The limits of the species are passed in, so none of this depends on the game data.

use crate::character::limit_breaks::LimitBreakRule;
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

    fn limit_breaks(&self) -> [i64; 5] {
        self.values.map(|stat| stat.limit_breaks())
    }

    /// What the next limit break of the stat costs, no matter whether it is at its maximum yet.
    pub fn limit_break_cost(&self, stat: Stat, rule: LimitBreakRule) -> i64 {
        debug_assert_eq!(self.kind, stat.kind());
        rule.next_cost(&self.limit_breaks(), stat.slot())
    }

    /// The costs of all stats which can only be raised with a limit break.
    pub fn limit_break_costs(&self, rule: LimitBreakRule) -> Vec<(Stat, i64)> {
        self.kind
            .stats()
            .into_iter()
            .filter(|stat| self.get(*stat).is_at_or_above_max())
            .map(|stat| (stat, self.limit_break_cost(stat, rule)))
            .collect()
    }

    pub fn invested_points(&self, rule: LimitBreakRule) -> i64 {
        rule.extra_points(&self.limit_breaks())
            + self
                .values
                .iter()
                .map(StatValue::invested_points)
                .sum::<i64>()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::level::calculate_level_from_experience;
    use crate::character::limit_breaks::LimitBreakRule::{PerStat, SharedBetweenStats};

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
        for rule in [SharedBetweenStats, PerStat] {
            let minimum = block([2, 2, 2, 2, 2], [2, 2, 2, 2, 2]);
            assert_eq!(0, minimum.invested_points(rule));
            let raised = block([3, 4, 2, 5, 3], [2, 2, 2, 2, 2]);
            assert_eq!(7, raised.invested_points(rule));
        }
    }

    #[test]
    fn limit_breaks_cost_extra_points() {
        // 6 is one limit break: 4 points above the minimum, plus one extra for the break.
        let one = block([6, 2, 2, 2, 2], [2, 2, 2, 2, 2]);
        assert_eq!(4 + 1, one.invested_points(SharedBetweenStats));
        assert_eq!(4 + 1, one.invested_points(PerStat));

        // Two limit breaks spread over stats: 1 + 2 extra points if shared, otherwise 1 + 1.
        let two = block([6, 6, 2, 2, 2], [2, 2, 2, 2, 2]);
        assert_eq!(4 + 4 + 3, two.invested_points(SharedBetweenStats));
        assert_eq!(4 + 4 + 2, two.invested_points(PerStat));
    }

    #[test]
    fn only_stats_at_the_maximum_have_limit_break_costs() {
        let none = block([2, 3, 4, 2, 3], [2, 2, 2, 2, 2]);
        assert!(none.limit_break_costs(SharedBetweenStats).is_empty());

        let some = block([7, 5, 4, 2, 3], [2, 2, 2, 2, 2]);
        assert_eq!(
            vec![(Stat::Strength, 4), (Stat::Dexterity, 4)],
            some.limit_break_costs(SharedBetweenStats)
        );
        assert_eq!(
            vec![(Stat::Strength, 4), (Stat::Dexterity, 2)],
            some.limit_break_costs(PerStat)
        );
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
}
