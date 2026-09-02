use crate::Error;
use crate::commands::{BuildUpdatedStatMessageStringResult, handle_error_during_message_edit};
use crate::shared::PoiseContext;
use crate::shared::data::Data;
use poise::Command;
use serenity::all::{ChannelId, EditMessage, MessageId};

mod add_wallet_owner;
mod create_wallet;
mod edit_wallet;
mod pay;
mod wallet_info;
mod withdraw;

pub fn get_all_commands() -> Vec<Command<Data, Error>> {
    vec![
        create_wallet::create_wallet(),
        add_wallet_owner::add_wallet_owner(),
        pay::pay(),
        withdraw::withdraw(),
        wallet_info::wallet_info(),
        edit_wallet::edit_wallet(),
    ]
}

pub async fn update_wallet_post<'a>(ctx: &PoiseContext<'a>, wallet_id: i64) {
    if let Some(result) = build_wallet_string(ctx, wallet_id).await {
        let message = ctx
            .serenity_context()
            .http
            .get_message(
                ChannelId::from(result.stat_channel_id as u64),
                MessageId::from(result.stat_message_id as u64),
            )
            .await;
        if let Ok(mut message) = message {
            if let Err(e) = message
                .edit(ctx, EditMessage::new().content(&result.message))
                .await
            {
                handle_error_during_message_edit(
                    ctx,
                    e,
                    message,
                    result.message,
                    None,
                    result.name,
                )
                .await;
            }
        }
    }
}

async fn build_wallet_string<'a>(
    ctx: &PoiseContext<'a>,
    wallet_id: i64,
) -> Option<BuildUpdatedStatMessageStringResult> {
    let entry = sqlx::query!(
        "SELECT name, bot_message_id, bot_message_channel_id, creation_timestamp \
            FROM wallet WHERE id = ? ORDER BY rowid LIMIT 1",
        wallet_id
    )
    .fetch_one(&ctx.data().database)
    .await;

    let owners = sqlx::query!(
        "SELECT character.name FROM character WHERE id in (\
                SELECT character_id FROM wallet_owner WHERE wallet_id = ?)",
        wallet_id
    )
    .fetch_all(&ctx.data().database)
    .await;

    let owner_line;
    if let Ok(owners) = owners {
        if owners.is_empty() {
            owner_line = String::new()
        } else if owners.len() == 1 {
            owner_line = format!("\n**Owner**: {}", owners.first().expect("len = 1").name);
        } else {
            owner_line = format!(
                "\n**Owners**: {}",
                owners
                    .iter()
                    .map(|x| x.name.clone())
                    .collect::<Vec<String>>()
                    .join(", ")
            );
        }
    } else {
        owner_line = String::new()
    }

    let wallet_content = sqlx::query!(
        "
SELECT currency_wallet.amount as amount, currency.emoji AS emoji
    FROM currency_wallet
JOIN currency
    ON currency.id = currency_wallet.currency_id
WHERE wallet_id = ?
ORDER BY currency.id",
        wallet_id
    )
    .fetch_all(&ctx.data().database)
    .await;

    let mut wallet_content_string = if let Ok(wallet_content) = wallet_content {
        wallet_content
            .iter()
            .filter(|x| x.amount > 0)
            .map(|x| format!("{} {}\n", x.amount, x.emoji))
            .collect()
    } else {
        String::new()
    };

    if wallet_content_string.is_empty() {
        wallet_content_string = String::from("-# Full of emptiness!")
    }

    match entry {
        Ok(entry) => Some(BuildUpdatedStatMessageStringResult {
            message: format!(
                "## 👛 {}{}\n{}",
                entry.name, owner_line, wallet_content_string
            ),
            name: entry.name,
            components: Vec::new(),
            stat_channel_id: entry.bot_message_channel_id,
            stat_message_id: entry.bot_message_id,
        }),
        Err(_) => None,
    }
}
