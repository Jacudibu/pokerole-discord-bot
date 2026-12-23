//! The settings of a server. The server has to be registered already, otherwise nothing changes.

use crate::character::limit_breaks::LimitBreakRule;
use crate::character::slots::SlotFormula;
use crate::errors::DatabaseError;
use sqlx::{Pool, Sqlite};

pub async fn set_dataset(
    database: &Pool<Sqlite>,
    guild_id: i64,
    dataset_id: i64,
) -> Result<(), DatabaseError> {
    sqlx::query!(
        "UPDATE guild SET data_source_id = ? WHERE id = ?",
        dataset_id,
        guild_id
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to set guild {guild_id} data source to {dataset_id}: {e:?}"
        ))
    })?;
    Ok(())
}

pub async fn set_name(
    database: &Pool<Sqlite>,
    guild_id: i64,
    name: &str,
) -> Result<(), DatabaseError> {
    sqlx::query!("UPDATE guild SET name = ? WHERE id = ?", name, guild_id)
        .execute(database)
        .await
        .map_err(|e| {
            DatabaseError::new(format!(
                "Error while trying to set guild {guild_id} name to {name}: {e:?}"
            ))
        })?;
    Ok(())
}

pub async fn set_action_log_channel(
    database: &Pool<Sqlite>,
    guild_id: i64,
    channel_id: Option<i64>,
) -> Result<(), DatabaseError> {
    sqlx::query!(
        "UPDATE guild SET action_log_channel_id = ? WHERE id = ?",
        channel_id,
        guild_id
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to set guild {guild_id} action log channel to {channel_id:?}: {e:?}"
        ))
    })?;
    Ok(())
}

pub async fn set_default_role(
    database: &Pool<Sqlite>,
    guild_id: i64,
    role_id: Option<i64>,
) -> Result<(), DatabaseError> {
    sqlx::query!(
        "UPDATE guild SET default_member_role_id = ? WHERE id = ?",
        role_id,
        guild_id
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to set guild {guild_id} default role to {role_id:?}: {e:?}"
        ))
    })?;
    Ok(())
}

pub async fn set_character_slot_formula(
    database: &Pool<Sqlite>,
    guild_id: i64,
    formula: SlotFormula,
) -> Result<(), DatabaseError> {
    let value = formula as i64;
    sqlx::query!(
        "UPDATE guild SET character_slot_formula = ? WHERE id = ?",
        value,
        guild_id
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to set guild {guild_id} character slot formula to {formula:?}: {e:?}"
        ))
    })?;
    Ok(())
}

pub async fn set_limit_break_rule(
    database: &Pool<Sqlite>,
    guild_id: i64,
    rule: LimitBreakRule,
) -> Result<(), DatabaseError> {
    let value = rule as i64;
    sqlx::query!(
        "UPDATE guild SET limit_break_rule = ? WHERE id = ?",
        value,
        guild_id
    )
    .execute(database)
    .await
    .map_err(|e| {
        DatabaseError::new(format!(
            "Error while trying to set guild {guild_id} limit break rule to {rule:?}: {e:?}"
        ))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    #[sqlx::test(migrations = "../../migrations")]
    async fn settings_are_stored(db: Pool<Sqlite>) -> TestResult {
        sqlx::query!("INSERT INTO guild (id) VALUES (1)")
            .execute(&db)
            .await?;

        set_dataset(&db, 1, 5).await?;
        set_name(&db, 1, "Home").await?;
        set_action_log_channel(&db, 1, Some(42)).await?;
        set_default_role(&db, 1, Some(43)).await?;

        let guild = sqlx::query!(
            "SELECT data_source_id, name, action_log_channel_id, default_member_role_id FROM guild WHERE id = 1"
        )
        .fetch_one(&db)
        .await?;
        assert_eq!(Some(5), guild.data_source_id);
        assert_eq!(Some("Home".to_string()), guild.name);
        assert_eq!(Some(42), guild.action_log_channel_id);
        assert_eq!(Some(43), guild.default_member_role_id);
        Ok(())
    }
}
