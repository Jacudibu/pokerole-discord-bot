//! How a wallet is displayed, and keeping its post up to date.

use crate::error_handling::handle_error_during_message_edit;
use backend::money::wallet_overview::{self, WalletOverview};
use pokerole_discord_bot::PoiseContext;
use serenity::all::{ChannelId, EditMessage, MessageId};

pub fn render_wallet(overview: &WalletOverview) -> String {
    let owner_line = match overview.owner_names.as_slice() {
        [] => String::new(),
        [owner] => format!("\n**Owner**: {owner}"),
        owners => format!("\n**Owners**: {}", owners.join(", ")),
    };

    let mut content: String = overview
        .content
        .iter()
        .map(|x| format!("{} {}\n", x.amount, x.currency_emoji))
        .collect();
    if content.is_empty() {
        content = String::from("-# Full of emptiness!");
    }

    format!("## 👛 {}{}\n{}", overview.name, owner_line, content)
}

/// Brings the wallet's post up to date. This runs after a change has been committed,
/// so failures don't fail the command.
pub async fn update_wallet_post(ctx: &PoiseContext<'_>, wallet_id: i64) {
    let overview = match wallet_overview::get_wallet_overview(&ctx.data().database, wallet_id).await
    {
        Ok(overview) => overview,
        Err(e) => {
            log::warn!("Failed to update the post of wallet {wallet_id}: {e}");
            return;
        }
    };

    let message = ctx
        .serenity_context()
        .http
        .get_message(
            ChannelId::from(overview.post_channel_id as u64),
            MessageId::from(overview.post_message_id as u64),
        )
        .await;
    if let Ok(mut message) = message {
        let content = render_wallet(&overview);
        if let Err(e) = message
            .edit(ctx, EditMessage::new().content(&content))
            .await
        {
            handle_error_during_message_edit(
                ctx.serenity_context(),
                e,
                message,
                content,
                None,
                overview.name,
                Some(ctx.channel_id()),
            )
            .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend::money::wallet_overview::CurrencyAmount;

    fn overview(owners: &[&str], content: Vec<CurrencyAmount>) -> WalletOverview {
        WalletOverview {
            name: "Team".into(),
            owner_names: owners.iter().map(|x| x.to_string()).collect(),
            content,
            post_channel_id: 0,
            post_message_id: 0,
        }
    }

    #[test]
    fn renders_empty_wallet() {
        assert_eq!(
            "## 👛 Team\n-# Full of emptiness!",
            render_wallet(&overview(&[], Vec::new()))
        );
    }

    #[test]
    fn renders_single_owner_and_content() {
        let content = vec![CurrencyAmount {
            amount: 25,
            currency_emoji: ":coin:".into(),
        }];

        assert_eq!(
            "## 👛 Team\n**Owner**: Ash\n25 :coin:\n",
            render_wallet(&overview(&["Ash"], content))
        );
    }

    #[test]
    fn renders_multiple_owners() {
        assert_eq!(
            "## 👛 Team\n**Owners**: Ash, Misty\n-# Full of emptiness!",
            render_wallet(&overview(&["Ash", "Misty"], Vec::new()))
        );
    }
}
