use crate::quest_post::quest_post;
use backend::quest::SelectionMechanism;
use backend::quest::creation::{self, CreationError, NewQuest};
use chrono::Utc;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext, send_error};
use serenity::all::{GetMessages, MessageType};

#[derive(Clone, Copy, poise::ChoiceParameter)]
pub enum SelectionMechanismChoice {
    #[name = "First Come First Serve"]
    FirstComeFirstServe,
    #[name = "GM Picks"]
    GMPicks,
    Random,
}

impl From<SelectionMechanismChoice> for SelectionMechanism {
    fn from(value: SelectionMechanismChoice) -> Self {
        match value {
            SelectionMechanismChoice::FirstComeFirstServe => Self::FirstComeFirstServe,
            SelectionMechanismChoice::GMPicks => Self::GMPicks,
            SelectionMechanismChoice::Random => Self::Random,
        }
    }
}

#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_quest(
    ctx: PoiseContext<'_>,
    #[min = 1_i64] max_participants: i64,
    selection_mechanism: SelectionMechanismChoice,
) -> Result<(), Error> {
    let reply = ctx
        .send(CreateReply::default().content("Creating Quest..."))
        .await?;
    let reply_message = reply.message().await?;
    let quest_id = ctx.channel_id().get() as i64;

    let messages = ctx
        .guild_channel()
        .await
        .unwrap()
        .messages(ctx, GetMessages::new().limit(50))
        .await
        .unwrap();

    if messages.len() > 40 {
        let _ = reply_message.delete(&ctx).await;
        return send_error(&ctx, "There have already been over 40 messages sent within this channel. Are you sure you are using this command in a freshly created forum post?").await;
    }

    let oldest_message_inside_channel = messages
        .iter()
        .min_by(|a, b| a.timestamp.cmp(&b.timestamp))
        .expect("There should be at least one message in this forum?");

    let quest = NewQuest {
        guild_id: ctx.guild_id().expect("Command is guild_only").get() as i64,
        quest_id,
        creator_id: ctx.author().id.get() as i64,
        bot_message_id: reply_message.id.get() as i64,
        description_message_id: oldest_message_inside_channel.id.get() as i64,
        maximum_participants: max_participants,
        mechanism: selection_mechanism.into(),
    };
    let result = creation::create_quest(&ctx.data().database, &quest, Utc::now().timestamp()).await;

    match result {
        Ok(_) => {
            let (text, buttons) = quest_post(ctx.serenity_context(), ctx.data(), quest_id).await?;
            reply
                .edit(
                    ctx,
                    CreateReply::default().content(text).components(buttons),
                )
                .await?;

            let _ = reply_message.pin(&ctx).await;
            let _ = oldest_message_inside_channel.pin(&ctx).await;

            for message in ctx
                .guild_channel()
                .await
                .unwrap()
                .messages(ctx, GetMessages::new())
                .await
                .unwrap()
            {
                if message.kind == MessageType::PinsAdd {
                    let _ = message.delete(&ctx).await;
                }
            }

            Ok(())
        }
        Err(e) => {
            let text = match e {
                CreationError::AlreadyExists => {
                    String::from("A quest was already created for this channel!")
                }
                CreationError::Database(e) => format!("**Something went wrong!**\n{e}"),
            };

            reply
                .edit(ctx, CreateReply::default().content(text))
                .await?;
            Ok(())
        }
    }
}
