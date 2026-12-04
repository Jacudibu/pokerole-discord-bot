//! The quests a character has completed.

use sqlx::{Pool, Sqlite};

pub async fn completed_quests(
    database: &Pool<Sqlite>,
    character_id: i64,
) -> Result<Vec<i64>, sqlx::Error> {
    let records = sqlx::query!(
        "SELECT quest_id FROM quest_completion WHERE character_id = ?",
        character_id
    )
    .fetch_all(database)
    .await?;
    Ok(records.into_iter().map(|x| x.quest_id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::completion::complete_quest;
    use crate::quest::test_data::{self, QUEST_ID};

    #[sqlx::test(migrations = "../../migrations")]
    async fn lists_only_the_quests_of_the_character(db: Pool<Sqlite>) {
        test_data::quest(&db, 5, &[1, 2]).await;
        complete_quest(&db, QUEST_ID, &[1], 1000).await.unwrap();

        assert_eq!(vec![QUEST_ID], completed_quests(&db, 1).await.unwrap());
        assert!(completed_quests(&db, 2).await.unwrap().is_empty());
    }
}
