//! Which game dataset a user looks at outside of servers.

use sqlx::{Pool, Sqlite};

/// Does nothing for users who are not in the database.
pub async fn select_data_source(
    database: &Pool<Sqlite>,
    user_id: i64,
    data_source_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE user SET last_data_source_id = ? WHERE id = ?",
        data_source_id,
        user_id
    )
    .execute(database)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn selection_is_stored(db: Pool<Sqlite>) -> Result<(), sqlx::Error> {
        sqlx::query!("INSERT INTO user (id) VALUES (1)")
            .execute(&db)
            .await?;

        select_data_source(&db, 1, 42).await?;

        let record = sqlx::query!("SELECT last_data_source_id FROM user WHERE id = 1")
            .fetch_one(&db)
            .await?;
        assert_eq!(Some(42), record.last_data_source_id);
        Ok(())
    }
}
