#[cfg(test)]
pub mod create_mock {
    use crate::shared::data::Data;
    use crate::shared::enums::QuestParticipantSelectionMechanism;
    use crate::shared::game_data::type_efficiency::TypeEfficiency;
    use crate::shared::game_data::{GameData, MultiSourceGameData};
    use chrono::Utc;
    use sqlx::{Pool, Sqlite};
    use std::collections::HashMap;
    use std::sync::Arc;

    /// The game data is empty, so tests don't depend on the external data repositories.
    pub async fn data(db: Pool<Sqlite>) -> Data {
        let game_data = MultiSourceGameData {
            base_data: Arc::new(GameData::default()),
            custom_data: Arc::new(HashMap::new()),
            type_efficiency: Arc::new(TypeEfficiency::new(HashMap::new())),
        };
        Data::new(db, Arc::new(game_data)).await
    }

    pub async fn user(db: &Pool<Sqlite>, user_id: i64) {
        let _ = sqlx::query!("INSERT INTO user (id) VALUES (?)", user_id)
            .execute(db)
            .await;
    }

    pub async fn guild(db: &Pool<Sqlite>, guild_id: i64) {
        let _ = sqlx::query!(
            "INSERT INTO guild (id, action_log_channel_id) VALUES (?, ?)",
            guild_id,
            0,
        )
        .execute(db)
        .await;

        let currency = sqlx::query!(
            "INSERT INTO currency(id, guild_id, name, emoji) VALUES (?, ?, ?, ?) RETURNING *",
            guild_id,
            guild_id,
            "Poke",
            "PokeEmojiCode"
        )
        .fetch_one(db)
        .await
        .unwrap();

        let _ = sqlx::query!(
            "UPDATE guild SET default_currency_id = ? WHERE id = ?",
            currency.id,
            guild_id,
        )
        .execute(db)
        .await;
    }

    pub async fn quest(
        db: &Pool<Sqlite>,
        channel_id: i64,
        guild_id: i64,
        creator_id: i64,
        bot_message_id: i64,
        max_participants: i64,
        mechanism: QuestParticipantSelectionMechanism,
    ) {
        let timestamp = Utc::now().timestamp();
        let _ = sqlx::query!("INSERT INTO quest (guild_id, channel_id, creator_id, bot_message_id, creation_timestamp, maximum_participant_count, participant_selection_mechanism) VALUES (?, ?, ?, ?, ?, ?, ?)",
            guild_id,
            channel_id,
            creator_id,
            bot_message_id,
            timestamp,
            max_participants,
            mechanism
        )
        .execute(db)
        .await;
    }

    pub async fn character(
        data: &Data,
        guild_id: i64,
        user_id: i64,
        character_id: i64,
        name: &String,
    ) {
        let timestamp = Utc::now().timestamp();
        let _ = sqlx::query!(
            "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, creation_date, experience) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
            character_id,
            user_id,
            guild_id,
            name,
            0,
            0,
            timestamp,
            0
        ).fetch_one(&data.database)
            .await;

        data.cache.update_character_names(&data.database).await;
    }

    pub async fn wallet(db: &Pool<Sqlite>, guild_id: i64, wallet_id: i64, name: &String) {
        let timestamp = Utc::now().timestamp();
        let _ = sqlx::query!("INSERT INTO wallet (id, name, guild_id, bot_message_channel_id, bot_message_id, creation_timestamp) VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
            wallet_id,
            name,
            guild_id,
            0,
            0,
            timestamp
        ).fetch_one(db)
            .await;
    }

    pub async fn quest_signup(db: &Pool<Sqlite>, quest_id: i64, character_id: i64) {
        let timestamp = Utc::now().timestamp();
        let _ = sqlx::query!(
            "INSERT INTO quest_signup (quest_id, character_id, timestamp) VALUES (?, ?, ?)",
            quest_id,
            character_id,
            timestamp
        )
        .execute(db)
        .await;
    }
}
