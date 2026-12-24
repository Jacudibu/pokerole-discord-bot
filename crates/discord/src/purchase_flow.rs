//! Telling a user why a purchase did not happen.

use crate::Error;
use backend::character::purchases::PurchaseError;
use backend::errors::CommandInvocationError;

/// The message shown to the user when a purchase did not happen.
pub fn render_purchase_error(error: &PurchaseError) -> &'static str {
    match error {
        PurchaseError::NotYourCharacter => "That's not your character!",
        PurchaseError::InsufficientFunds => "You don't have enough money!",
        PurchaseError::BackpackChanged => {
            "Your backpack has changed in the meantime, please try again!"
        }
        PurchaseError::AlreadyUnlocked => "Your hidden ability is already unlocked!",
        PurchaseError::Database(_) => "Something went wrong, please try again!",
    }
}

/// Turns a failed quote into what the global error handler shows to the user.
/// Only database failures are logged, the rest are the user's mistakes.
pub fn quote_error(error: PurchaseError) -> Error {
    let result = CommandInvocationError::new(render_purchase_error(&error));
    match error {
        PurchaseError::Database(_) => result.should_be_logged().into(),
        _ => result.into(),
    }
}
