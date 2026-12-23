//! What it costs to raise stats above the maximum of the species.

use sqlx::{Sqlite, SqliteExecutor};

/// Every limit break costs one more point than the one before it, starting with one extra point
/// on top of the regular one. The rule decides which limit breaks count as "before".
/// The values are stored in the database, so they must not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LimitBreakRule {
    /// The limit breaks of all stats of the same kind are counted together.
    #[default]
    SharedBetweenStats = 1,
    /// Every stat only counts its own limit breaks.
    PerStat = 2,
}

impl LimitBreakRule {
    fn from_database(value: i64) -> Option<Self> {
        [Self::SharedBetweenStats, Self::PerStat]
            .into_iter()
            .find(|x| *x as i64 == value)
    }

    /// All points needed for the next limit break of the stat at `index`,
    /// given the limit breaks every stat has already.
    pub fn next_cost(self, limit_breaks: &[i64; 5], index: usize) -> i64 {
        let previous = match self {
            Self::SharedBetweenStats => limit_breaks.iter().sum(),
            Self::PerStat => limit_breaks[index],
        };
        2 + previous
    }

    /// What the limit breaks cost on top of the one point every stat increase costs.
    pub fn extra_points(self, limit_breaks: &[i64; 5]) -> i64 {
        let sum_up_to = |count: i64| count * (count + 1) / 2;
        match self {
            Self::SharedBetweenStats => sum_up_to(limit_breaks.iter().sum()),
            Self::PerStat => limit_breaks.iter().copied().map(sum_up_to).sum(),
        }
    }
}

/// Unknown servers use the default rule.
pub async fn load_limit_break_rule(
    database: impl SqliteExecutor<'_, Database = Sqlite>,
    guild_id: i64,
) -> Result<LimitBreakRule, sqlx::Error> {
    Ok(
        sqlx::query!("SELECT limit_break_rule FROM guild WHERE id = ?", guild_id)
            .fetch_optional(database)
            .await?
            .and_then(|x| LimitBreakRule::from_database(x.limit_break_rule))
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::settings::set_limit_break_rule;
    use sqlx::Pool;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    const RULES: [LimitBreakRule; 2] =
        [LimitBreakRule::SharedBetweenStats, LimitBreakRule::PerStat];

    #[test]
    fn the_first_limit_break_costs_one_extra_point() {
        for rule in RULES {
            assert_eq!(2, rule.next_cost(&[0; 5], 0), "{rule:?}");
            assert_eq!(0, rule.extra_points(&[0; 5]), "{rule:?}");
            assert_eq!(1, rule.extra_points(&[1, 0, 0, 0, 0]), "{rule:?}");
        }
    }

    #[test]
    fn shared_costs_grow_with_every_stat() {
        let rule = LimitBreakRule::SharedBetweenStats;
        assert_eq!(5, rule.next_cost(&[2, 1, 0, 0, 0], 0));
        assert_eq!(5, rule.next_cost(&[2, 1, 0, 0, 0], 4));
        assert_eq!(1 + 2 + 3, rule.extra_points(&[2, 1, 0, 0, 0]));
    }

    #[test]
    fn per_stat_costs_ignore_other_stats() {
        let rule = LimitBreakRule::PerStat;
        assert_eq!(4, rule.next_cost(&[2, 1, 0, 0, 0], 0));
        assert_eq!(3, rule.next_cost(&[2, 1, 0, 0, 0], 1));
        assert_eq!(2, rule.next_cost(&[2, 1, 0, 0, 0], 4));
        assert_eq!((1 + 2) + 1, rule.extra_points(&[2, 1, 0, 0, 0]));
    }

    /// Paying step by step has to add up to what the finished stats are worth.
    #[test]
    fn single_costs_add_up_to_the_extra_points() {
        for rule in RULES {
            let mut limit_breaks = [0; 5];
            let mut paid = 0;
            for index in [0, 1, 0, 4, 1, 0] {
                paid += rule.next_cost(&limit_breaks, index);
                limit_breaks[index] += 1;
                let increases: i64 = limit_breaks.iter().sum();
                assert_eq!(
                    paid,
                    increases + rule.extra_points(&limit_breaks),
                    "{rule:?}"
                );
            }
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn the_rule_is_stored_per_server(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1), (2)")
            .execute(&db)
            .await?;

        set_limit_break_rule(&db, 1, LimitBreakRule::PerStat).await?;

        assert_eq!(
            LimitBreakRule::PerStat,
            load_limit_break_rule(&db, 1).await?
        );
        for other_guild in [2, 999] {
            assert_eq!(
                LimitBreakRule::SharedBetweenStats,
                load_limit_break_rule(&db, other_guild).await?
            );
        }
        Ok(())
    }
}
