//! `/setting_time_offset`. The selection is handled in `interactions::time_offset`.

use crate::interactions::time_offset::select_menus;
use backend::time_offset::{TimeOffset, load_time_offset};
use chrono::{DateTime, FixedOffset, Utc};
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};

/// Open a dialogue to select your local timezone.
#[poise::command(slash_command)]
pub async fn setting_time_offset(ctx: PoiseContext<'_>) -> Result<(), Error> {
    let user_id = ctx.author().id.get() as i64;
    let offset = load_time_offset(&ctx.data().database, user_id).await?;
    let now = Utc::now();

    ctx.send(
        CreateReply::default()
            .ephemeral(true)
            .content(render(offset, now))
            .components(select_menus(now)),
    )
    .await?;
    Ok(())
}

/// The local time at the given offset.
pub fn local_time(now: DateTime<Utc>, offset: TimeOffset) -> DateTime<FixedOffset> {
    let seconds = (offset.hours * 60 + offset.minutes) * 60;
    let offset = FixedOffset::east_opt(seconds as i32).expect("Should never be out of bounds");
    now.with_timezone(&offset)
}

fn render(offset: Option<TimeOffset>, now: DateTime<Utc>) -> String {
    match offset {
        None => "Select your local time from one of the two lists below.".to_string(),
        Some(offset) => format!(
            "According to your current setting, your local time should be {} right now. If this is not correct, you can select your local time from one of the two lists below.",
            local_time(now, offset).format("%m-%d %H:%M")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_local_time_is_shown() {
        let now = DateTime::from_timestamp(0, 0).unwrap();
        let offset = TimeOffset {
            hours: -9,
            minutes: -30,
        };

        assert!(render(Some(offset), now).contains("should be 12-31 14:30 right now"));
        assert_eq!(
            "Select your local time from one of the two lists below.",
            render(None, now)
        );
    }
}
