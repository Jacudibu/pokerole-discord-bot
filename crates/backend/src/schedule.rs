//! When the recurring jobs run next. All times are UTC.

use chrono::{DateTime, Datelike, Days, Utc};

/// The weekly reset runs every Monday at 00:01.
pub fn next_weekly_reset(now: DateTime<Utc>) -> DateTime<Utc> {
    let days_until_next_monday = 7 - u64::from(now.weekday().num_days_from_monday());
    (now.date_naive() + Days::new(days_until_next_monday))
        .and_hms_opt(0, 1, 0)
        .expect("00:01 exists on every day")
        .and_utc()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(value: &str) -> DateTime<Utc> {
        value.parse().expect("test times should be valid")
    }

    #[test]
    fn weekly_reset_runs_on_the_following_monday() {
        for now in [
            "2026-11-30T00:00:00Z",
            "2026-11-30T00:01:00Z",
            "2026-12-03T17:00:00Z",
            "2026-12-06T23:59:59Z",
        ] {
            assert_eq!(
                time("2026-12-07T00:01:00Z"),
                next_weekly_reset(time(now)),
                "{now}"
            );
        }
    }

    #[test]
    fn weekly_reset_works_across_years() {
        assert_eq!(
            time("2027-01-04T00:01:00Z"),
            next_weekly_reset(time("2026-12-31T12:00:00Z"))
        );
    }
}
