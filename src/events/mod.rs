use crate::Error;
use crate::shared::data::Data;
use serenity::all::FullEvent;

mod guild_member_removal;

type FrameworkContext<'a> = poise::FrameworkContext<'a, Data, Error>;

pub async fn handle_events<'a>(
    event: &FullEvent,
    framework: FrameworkContext<'a>,
) -> Result<(), Error> {
    match event {
        FullEvent::GuildMemberRemoval { guild_id, user, .. } => {
            guild_member_removal::handle_guild_member_removal(
                framework.serenity_context,
                framework.user_data,
                guild_id,
                user,
            )
            .await
        }
        _ => Ok(()),
    }
}
