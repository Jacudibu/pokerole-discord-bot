//! `/timestamp`

use crate::{Error, PoiseContext};
use backend::errors::CommandInvocationError;
use backend::time_offset::{LocalTimeInput, TimeOffset, load_time_offset, unix_timestamp};
use chrono::{DateTime, Utc};
use poise::CreateReply;

/// Create a timestamp which automagically displays local time for everyone.
#[poise::command(slash_command)]
pub async fn timestamp(
    ctx: PoiseContext<'_>,
    #[description = "Which minute? Default now."] minute: Option<u8>,
    #[description = "Which hour? Default now."] hour: Option<u8>,
    #[description = "Which day? Default today."] day: Option<u8>,
    #[description = "Which month? Default this month."] month: Option<u8>,
    #[description = "Which year? Default this year."] year: Option<u16>,
) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let offset = load_time_offset(&ctx.data().database, user_id).await?;
    let now = Utc::now();
    let input = LocalTimeInput {
        minute,
        hour,
        day,
        month,
        year,
    };
    let timestamp = unix_timestamp(input, offset.unwrap_or(TimeOffset::UTC), now)
        .map_err(|e| CommandInvocationError::new(e.to_string()))?;

    if offset.is_none() {
        ctx.send(
            CreateReply::default()
                .content(render_settings_hint(now))
                .ephemeral(true),
        )
        .await?;
    }

    ctx.say(render_timestamp(timestamp)).await?;
    Ok(())
}

fn render_settings_hint(now: DateTime<Utc>) -> String {
    format!(
        "Looks like you don't have your timezone set up!
Right now, the time you need to enter is in UTC, which means **right now it is {}**.
In order to change this, use `/setting_time_offset` and select your local time from the list there.",
        now.format("%Y-%m-%d %H:%M")
    )
}

/// The rendered timestamp, followed by its source to copy it from.
fn render_timestamp(timestamp: i64) -> String {
    let result = format!("<t:{timestamp}:f> (<t:{timestamp}:R>)");
    format!("{result}\n`{result}`\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_is_shown_and_can_be_copied() {
        assert_eq!(
            "<t:42:f> (<t:42:R>)\n`<t:42:f> (<t:42:R>)`\n",
            render_timestamp(42)
        );
    }

    #[test]
    fn hint_contains_the_current_utc_time() {
        let now = DateTime::from_timestamp(0, 0).unwrap();

        assert!(render_settings_hint(now).contains("**right now it is 1970-01-01 00:00**"));
    }
}
