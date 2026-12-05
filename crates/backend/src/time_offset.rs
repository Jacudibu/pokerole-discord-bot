//! The difference between a user's local time and UTC.

use sqlx::{Pool, Sqlite};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeOffset {
    pub hours: i64,
    pub minutes: i64,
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
