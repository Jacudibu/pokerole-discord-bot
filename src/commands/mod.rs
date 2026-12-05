use crate::Error;
use crate::shared::PoiseContext;
use crate::shared::data::Data;
use poise::{Command, CreateReply, ReplyHandle};

mod prune_emojis;

pub fn get_all_global_commands() -> Vec<Command<Data, Error>> {
    vec![
        prune_emojis::prune_emojis(),
        //prune_emojis::prune_emojis(),
    ]
}

pub async fn send_ephemeral_reply<'a>(
    ctx: &PoiseContext<'a>,
    content: impl Into<String>,
) -> Result<ReplyHandle<'a>, serenity::Error> {
    ctx.send(CreateReply::default().content(content).ephemeral(true))
        .await
}
