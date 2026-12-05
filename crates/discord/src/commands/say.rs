use crate::constants::DISCORD_MESSAGE_LENGTH_LIMIT;
use crate::message_splitting::split_long_messages_with_custom_max_length;
use crate::{Error, PoiseContext};

/// Make the k4rpOS say something.
#[poise::command(slash_command, default_member_permissions = "ADMINISTRATOR")]
pub async fn say(ctx: PoiseContext<'_>, text: String) -> Result<(), Error> {
    for text in split_long_messages_with_custom_max_length(
        text,
        DISCORD_MESSAGE_LENGTH_LIMIT - WRAPPER_LENGTH,
    ) {
        ctx.say(wrap(&text)).await?;
    }
    Ok(())
}

/// Characters which [wrap] adds to the text.
const WRAPPER_LENGTH: usize = 2 * 4;

fn wrap(text: &str) -> String {
    format!("```[{text}]```")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_text_in_a_codeblock() {
        assert_eq!("```[Hello]```", wrap("Hello"));
        assert_eq!(WRAPPER_LENGTH, wrap("").len());
    }
}
