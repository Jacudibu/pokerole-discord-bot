use serenity::all::ChannelId;

pub const ERROR_LOG_CHANNEL: ChannelId = ChannelId::new(1188864512439369779);
pub use backend::character::purchases::DEFAULT_BACKPACK_SLOTS;
pub const DISCORD_MESSAGE_LENGTH_LIMIT: usize = 2000;

pub const COC_SERVER_ID: u64 = 1435427927800938609;

pub mod discord_error_codes {
    pub const ARCHIVED_THREAD: isize = 50083;
}
