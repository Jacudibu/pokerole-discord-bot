use chrono::Utc;
use sqlx::{Pool, Sqlite};

use crate::commands::autocompletion::autocomplete_character_name;
use crate::commands::character_commands::build_character_list;
use crate::commands::{Error, parse_character_names, parse_variadic_args, send_error};
use crate::shared::PoiseContext;
use crate::shared::character::update_character_post_with_poise_context;

/// Use this to increase the quest completion counter.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn complete_quest(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let args = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );

    let channel_id = ctx.channel_id().get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only!");

    let existing_quest = sqlx::query!("SELECT * FROM quest WHERE channel_id = ?", channel_id)
        .fetch_optional(&ctx.data().database)
        .await?;

    if existing_quest.is_none() {
        return send_error(
            &ctx,
            "Doesn't look like there was a quest created within this channel!",
        )
        .await;
    }

    let characters = parse_character_names(&ctx, guild_id.get(), &args).await?;
    let character_ids: Vec<i64> = characters.iter().map(|x| x.id).collect();
    persist_completion(
        &ctx.data().database,
        channel_id,
        &character_ids,
        Utc::now().timestamp(),
    )
    .await?;

    ctx.say(format!(
        "{} completed a quest!",
        build_character_list(&characters)
    ))
    .await?;

    for x in characters {
        update_character_post_with_poise_context(&ctx, x.id).await;
    }

    Ok(())
}

/// Writes everything or nothing. Completing a quest again, for example to add a
/// forgotten character, keeps the original completion time.
async fn persist_completion(
    db: &Pool<Sqlite>,
    channel_id: i64,
    character_ids: &[i64],
    timestamp: i64,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;

    sqlx::query!(
        "UPDATE quest SET completion_timestamp = COALESCE(completion_timestamp, ?) WHERE channel_id = ?",
        timestamp,
        channel_id
    )
    .execute(&mut *transaction)
    .await?;

    for character_id in character_ids {
        sqlx::query!(
            "INSERT INTO quest_completion (quest_id, character_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            channel_id,
            character_id,
        )
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await
}

#[cfg(test)]
mod tests {
    use super::persist_completion;
    use crate::shared::enums::QuestParticipantSelectionMechanism;
    use crate::{Error, database_mocks};
    use sqlx::{Pool, Sqlite};

    async fn setup(db: &Pool<Sqlite>) {
        let data = database_mocks::create_mock::data(db.clone()).await;
        database_mocks::create_mock::guild(db, 300).await;
        database_mocks::create_mock::user(db, 200).await;
        database_mocks::create_mock::quest(
            db,
            100,
            300,
            200,
            400,
            5,
            QuestParticipantSelectionMechanism::Random,
        )
        .await;
        database_mocks::create_mock::character(&data, 300, 200, 500, &String::from("test")).await;
    }

    async fn completion_timestamp(db: &Pool<Sqlite>) -> Result<Option<i64>, Error> {
        let quest = sqlx::query!("SELECT completion_timestamp FROM quest WHERE channel_id = 100")
            .fetch_one(db)
            .await?;
        Ok(quest.completion_timestamp)
    }

    #[sqlx::test]
    async fn completing_again_keeps_first_timestamp(db: Pool<Sqlite>) -> Result<(), Error> {
        setup(&db).await;

        persist_completion(&db, 100, &[500], 1000).await?;
        persist_completion(&db, 100, &[500], 2000).await?;

        assert_eq!(Some(1000), completion_timestamp(&db).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn failure_writes_nothing(db: Pool<Sqlite>) -> Result<(), Error> {
        setup(&db).await;

        // Character 999 does not exist, which violates the foreign key.
        let result = persist_completion(&db, 100, &[500, 999], 1000).await;

        assert!(result.is_err());
        assert_eq!(None, completion_timestamp(&db).await?);
        let completions = sqlx::query!("SELECT character_id FROM quest_completion")
            .fetch_all(&db)
            .await?;
        assert!(completions.is_empty());
        Ok(())
    }
}
