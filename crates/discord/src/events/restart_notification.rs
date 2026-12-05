//! Tells the status channel that the bot restarted, and whether the game data has issues.

use crate::data::Data;
use crate::message_splitting::split_long_messages;
use serenity::all::{ChannelId, Context, CreateMessage};

/// Sends the notification in the background.
pub fn send(ctx: &Context, data: &Data) {
    let Ok(channel_id) = std::env::var("STATUS_CHANNEL_ID") else {
        log::info!("STATUS_CHANNEL_ID is not defined, so we won't post any status updates.");
        return;
    };
    let Ok(channel_id) = channel_id.parse() else {
        return;
    };
    let channel_id = ChannelId::new(channel_id);

    let mut issues = Vec::new();
    if let Some(base_issues) = &data.game.base_data.issues {
        issues.push(("Base Data".to_string(), base_issues.to_string()));
    }
    for dataset in data.game.custom_data.values() {
        if let Some(dataset_issues) = &dataset.issues {
            issues.push((dataset.name.clone(), dataset_issues.to_string()));
        }
    }
    let message = render(&issues);

    let ctx = ctx.clone();
    tokio::spawn(async move {
        for message in split_long_messages(message) {
            let _ = channel_id
                .send_message(&ctx, CreateMessage::new().content(message))
                .await;
        }
    });
}

/// `issues` holds the name and the issues of every dataset which has some.
fn render(issues: &[(String, String)]) -> String {
    let summary = if issues.is_empty() {
        String::from("*Yay, all data looks good! Enjoy the day!~*")
    } else {
        let datasets: String = issues
            .iter()
            .map(|(name, issues)| format!("**{name}**:\n{issues}\n"))
            .collect();
        format!("### Some Data Issues where detected:\n{datasets}")
    };

    format!("## The Bot just restarted.\n{summary}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_issues() {
        assert_eq!(
            "## The Bot just restarted.\n*Yay, all data looks good! Enjoy the day!~*",
            render(&[])
        );
    }

    #[test]
    fn issues_are_listed_per_dataset() {
        let issues = [
            ("Base Data".to_string(), "first".to_string()),
            ("Custom".to_string(), "second".to_string()),
        ];

        assert_eq!(
            "## The Bot just restarted.\n### Some Data Issues where detected:\n**Base Data**:\nfirst\n**Custom**:\nsecond\n",
            render(&issues)
        );
    }
}
