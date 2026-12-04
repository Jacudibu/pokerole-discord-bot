use sqlx::{Pool, Sqlite};

pub const GUILD_ID: i64 = 100;
pub const QUEST_ID: i64 = 200;
pub const OWNER_ID: i64 = 300;
pub const PLAYER_ID: i64 = 301;

/// A quest by [OWNER_ID] and the given characters of [PLAYER_ID], none of them signed up.
pub async fn quest(db: &Pool<Sqlite>, maximum_participants: i64, character_ids: &[i64]) {
    sqlx::query!(
        "INSERT INTO guild (id, action_log_channel_id) VALUES (?, 0)",
        GUILD_ID
    )
    .execute(db)
    .await
    .unwrap();
    for user_id in [OWNER_ID, PLAYER_ID] {
        sqlx::query!("INSERT INTO user (id) VALUES (?)", user_id)
            .execute(db)
            .await
            .unwrap();
    }
    sqlx::query!(
        "INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, maximum_participant_count, participant_selection_mechanism) VALUES (?, ?, ?, 0, 0, ?, 3)",
        GUILD_ID,
        QUEST_ID,
        OWNER_ID,
        maximum_participants
    )
    .execute(db)
    .await
    .unwrap();
    for &character_id in character_ids {
        let name = format!("character{character_id}");
        sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, creation_date, experience) VALUES (?, ?, ?, ?, 0, 0, 0, 0)",
            character_id,
            PLAYER_ID,
            GUILD_ID,
            name
        )
        .execute(db)
        .await
        .unwrap();
    }
}
