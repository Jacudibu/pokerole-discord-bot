//! When the recurring jobs run next. All times are UTC.

use chrono::{DateTime, Datelike, Days, Months, TimeDelta, Timelike, Utc};

/// The weekly reset runs every Monday at 00:01.
pub fn next_weekly_reset(now: DateTime<Utc>) -> DateTime<Utc> {
    let days_until_next_monday = 7 - u64::from(now.weekday().num_days_from_monday());
    (now.date_naive() + Days::new(days_until_next_monday))
        .and_hms_opt(0, 1, 0)
        .expect("00:01 exists on every day")
        .and_utc()
}

/// The monthly reset runs on the first day of every month at 00:02.
pub fn next_monthly_reset(now: DateTime<Utc>) -> DateTime<Utc> {
    let first_of_this_month = now
        .date_naive()
        .with_day(1)
        .expect("every month has a first day");
    (first_of_this_month + Months::new(1))
        .and_hms_opt(0, 2, 0)
        .expect("00:02 exists on every day")
        .and_utc()
}

/// Backups are made at 00:00 and 12:00.
///
/// A time less than two minutes ahead is skipped, so that waking up slightly too early
/// doesn't lead to a second backup right after the first one.
pub fn next_backup(now: DateTime<Utc>) -> DateTime<Utc> {
    let earliest = now + TimeDelta::minutes(2);
    let hours_until_next_run = i64::from(12 - earliest.hour() % 12);
    let start_of_hour = earliest
        .date_naive()
        .and_hms_opt(earliest.hour(), 0, 0)
        .expect("every full hour of a day exists")
        .and_utc();
    start_of_hour + TimeDelta::hours(hours_until_next_run)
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

    #[test]
    fn monthly_reset_runs_on_the_first_of_the_following_month() {
        for (now, expected) in [
            ("2026-11-01T00:00:00Z", "2026-12-01T00:02:00Z"),
            ("2027-01-31T23:59:59Z", "2027-02-01T00:02:00Z"),
            ("2026-12-15T12:00:00Z", "2027-01-01T00:02:00Z"),
        ] {
            assert_eq!(time(expected), next_monthly_reset(time(now)), "{now}");
        }
    }

    #[test]
    fn backups_run_at_midnight_and_noon() {
        for (now, expected) in [
            ("2026-12-04T00:00:00Z", "2026-12-04T12:00:00Z"),
            ("2026-12-04T09:30:00Z", "2026-12-04T12:00:00Z"),
            ("2026-12-04T12:00:00Z", "2026-12-05T00:00:00Z"),
            ("2026-12-31T18:00:00Z", "2027-01-01T00:00:00Z"),
        ] {
            assert_eq!(time(expected), next_backup(time(now)), "{now}");
        }
    }

    #[test]
    fn a_backup_which_is_about_to_be_due_is_skipped() {
        assert_eq!(
            time("2026-12-05T12:00:00Z"),
            next_backup(time("2026-12-04T23:59:59Z"))
        );
    }
}
