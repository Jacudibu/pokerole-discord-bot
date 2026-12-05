//! The difference between a user's local time and UTC.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Timelike, Utc};
use sqlx::{Pool, Sqlite};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeOffset {
    pub hours: i64,
    pub minutes: i64,
}

impl TimeOffset {
    pub const UTC: Self = Self {
        hours: 0,
        minutes: 0,
    };
}

/// The local time at the given offset.
pub fn local_time(now: DateTime<Utc>, offset: TimeOffset) -> DateTime<FixedOffset> {
    now.with_timezone(&fixed_offset(offset))
}

fn fixed_offset(offset: TimeOffset) -> FixedOffset {
    let seconds = (offset.hours * 60 + offset.minutes) * 60;
    FixedOffset::east_opt(seconds as i32).expect("Should never be out of bounds")
}

/// A point in the user's local time. Missing parts are taken from the current time.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalTimeInput {
    pub minute: Option<u8>,
    pub hour: Option<u8>,
    pub day: Option<u8>,
    pub month: Option<u8>,
    pub year: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimestampError {
    InvalidDate { year: u16, month: u8, day: u8 },
    InvalidTime { hour: u8, minute: u8 },
}

impl fmt::Display for TimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDate { year, month, day } => {
                write!(f, "{year:04}-{month:02}-{day:02} is not a valid date.")
            }
            Self::InvalidTime { hour, minute } => {
                write!(f, "{hour:02}:{minute:02} is not a valid time.")
            }
        }
    }
}

impl std::error::Error for TimestampError {}

/// The unix timestamp of the full minute described by `input`.
pub fn unix_timestamp(
    input: LocalTimeInput,
    offset: TimeOffset,
    now: DateTime<Utc>,
) -> Result<i64, TimestampError> {
    let local_now = local_time(now, offset);
    let minute = input.minute.unwrap_or(local_now.minute() as u8);
    let hour = input.hour.unwrap_or(local_now.hour() as u8);
    let day = input.day.unwrap_or(local_now.day() as u8);
    let month = input.month.unwrap_or(local_now.month() as u8);
    let year = input.year.unwrap_or(local_now.year() as u16);

    let local = NaiveDate::from_ymd_opt(year.into(), month.into(), day.into())
        .ok_or(TimestampError::InvalidDate { year, month, day })?
        .and_hms_opt(hour.into(), minute.into(), 0)
        .ok_or(TimestampError::InvalidTime { hour, minute })?;

    let offset_seconds = i64::from(fixed_offset(offset).local_minus_utc());
    Ok(local.and_utc().timestamp() - offset_seconds)
}

/// `None` if the user has not set one up.
pub async fn load_time_offset(
    database: &Pool<Sqlite>,
    user_id: i64,
) -> Result<Option<TimeOffset>, sqlx::Error> {
    let record = sqlx::query!(
        "SELECT setting_time_offset_hours, setting_time_offset_minutes FROM user WHERE id = ?",
        user_id
    )
    .fetch_optional(database)
    .await?;

    Ok(record.and_then(|record| {
        Some(TimeOffset {
            hours: record.setting_time_offset_hours?,
            minutes: record.setting_time_offset_minutes?,
        })
    }))
}

/// Creates the user if necessary.
pub async fn store_time_offset(
    database: &Pool<Sqlite>,
    user_id: i64,
    offset: TimeOffset,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO user (id, setting_time_offset_hours, setting_time_offset_minutes) VALUES (?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET \
         setting_time_offset_hours = excluded.setting_time_offset_hours, \
         setting_time_offset_minutes = excluded.setting_time_offset_minutes",
        user_id,
        offset.hours,
        offset.minutes
    )
    .execute(database)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(timestamp: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(timestamp, 0).unwrap()
    }

    #[test]
    fn missing_parts_are_taken_from_the_local_time() {
        // 1970-01-01 00:00:42 UTC is still 1969-12-31 14:30 at -09:30.
        let offset = TimeOffset {
            hours: -9,
            minutes: -30,
        };

        assert_eq!(
            Ok(0),
            unix_timestamp(LocalTimeInput::default(), offset, at(42))
        );
    }

    #[test]
    fn input_is_read_as_local_time() {
        let input = LocalTimeInput {
            minute: Some(30),
            hour: Some(3),
            day: Some(2),
            month: Some(1),
            year: Some(1970),
        };
        let offset = TimeOffset {
            hours: 2,
            minutes: 0,
        };

        assert_eq!(
            Ok(24 * 3600 + 3600 + 30 * 60),
            unix_timestamp(input, offset, at(0))
        );
    }

    #[test]
    fn impossible_dates_and_times_are_rejected() {
        let date = LocalTimeInput {
            day: Some(30),
            month: Some(2),
            ..Default::default()
        };
        let time = LocalTimeInput {
            hour: Some(24),
            ..Default::default()
        };

        assert_eq!(
            Err(TimestampError::InvalidDate {
                year: 1970,
                month: 2,
                day: 30
            }),
            unix_timestamp(date, TimeOffset::UTC, at(0))
        );
        assert_eq!(
            Err(TimestampError::InvalidTime {
                hour: 24,
                minute: 0
            }),
            unix_timestamp(time, TimeOffset::UTC, at(0))
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn offset_is_stored_and_replaced(db: Pool<Sqlite>) -> Result<(), sqlx::Error> {
        assert_eq!(None, load_time_offset(&db, 1).await?);

        for (hours, minutes) in [(2, 0), (-9, -30)] {
            let offset = TimeOffset { hours, minutes };
            store_time_offset(&db, 1, offset).await?;
            assert_eq!(Some(offset), load_time_offset(&db, 1).await?);
        }
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn existing_user_without_offset_has_none(db: Pool<Sqlite>) -> Result<(), sqlx::Error> {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(&db)
            .await?;

        assert_eq!(None, load_time_offset(&db, 1).await?);
        Ok(())
    }
}
