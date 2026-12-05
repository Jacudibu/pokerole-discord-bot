//! The bot's own error log channel, and which errors get logged.

use crate::Error;
use crate::constants::ERROR_LOG_CHANNEL;
use backend::errors::CommandInvocationError;
use serenity::all::{Context, CreateMessage};

pub async fn send_error_to_log_channel(ctx: &Context, message: impl Into<String>) {
    let _ = ERROR_LOG_CHANNEL
        .send_message(ctx, CreateMessage::new().content(message))
        .await;
}

/// Expected errors, such as invalid input, are only logged if they ask for it.
pub fn should_be_logged(error: &Error) -> bool {
    error
        .downcast_ref::<CommandInvocationError>()
        .is_none_or(|e| e.log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expected_errors_are_only_logged_on_request() {
        let expected: Error = CommandInvocationError::new("nope").into();
        let marked: Error = CommandInvocationError::new("odd").should_be_logged().into();
        let unexpected: Error = "broken".into();

        assert!(!should_be_logged(&expected));
        assert!(should_be_logged(&marked));
        assert!(should_be_logged(&unexpected));
    }
}
