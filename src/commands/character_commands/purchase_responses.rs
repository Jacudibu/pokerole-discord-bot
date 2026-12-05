use backend::character::purchases::PurchaseError;

/// The message shown to the user when a purchase did not happen.
pub fn render_purchase_error(error: &PurchaseError) -> &'static str {
    match error {
        PurchaseError::InsufficientFunds => "You don't have enough money!",
        PurchaseError::BackpackChanged => {
            "Your backpack has changed in the meantime, please try again!"
        }
        PurchaseError::AlreadyUnlocked => "Your hidden ability is already unlocked!",
        PurchaseError::Database(_) => "Something went wrong, please try again!",
    }
}
