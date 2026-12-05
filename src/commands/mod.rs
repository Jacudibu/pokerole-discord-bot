use crate::Error;
use crate::shared::PoiseContext;
use crate::shared::data::Data;
use poise::{Command, CreateReply, ReplyHandle};

mod timestamp;

mod pin_or_unpin;
mod prune_emojis;

pub fn get_all_global_commands() -> Vec<Command<Data, Error>> {
    vec![
        timestamp::timestamp(),
        prune_emojis::prune_emojis(),
        //prune_emojis::prune_emojis(),
        pin_or_unpin::pin_or_unpin(),
    ]
}

pub async fn send_ephemeral_reply<'a>(
    ctx: &PoiseContext<'a>,
    content: impl Into<String>,
) -> Result<ReplyHandle<'a>, serenity::Error> {
    ctx.send(CreateReply::default().content(content).ephemeral(true))
        .await
}
