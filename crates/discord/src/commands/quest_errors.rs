use crate::Error;
use backend::errors::ValidationError;
use backend::quest::QuestError;

pub fn into_command_error(error: QuestError) -> Error {
    match error {
        QuestError::NotFound => {
            ValidationError::new("Doesn't look like there was a quest created within this channel!")
                .into()
        }
        QuestError::Database(e) => e.into(),
    }
}
