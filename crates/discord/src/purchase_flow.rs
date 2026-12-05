//! Asking a user to confirm a purchase, and telling them how it went.

use crate::button_building::create_button;
use backend::character::purchases::PurchaseError;
use poise::{CreateReply, ReplyHandle};
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::{ButtonStyle, CreateActionRow};
use std::time::Duration;

const CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(30);

/// A question about a purchase which still has its buttons.
pub struct PendingPurchase<'a> {
    ctx: PoiseContext<'a>,
    reply: ReplyHandle<'a>,
    question: String,
}

/// Asks the author of the command whether to go through with it.
///
/// Returns `None` if they declined or did not answer, after saying so.
pub async fn ask_for_confirmation<'a>(
    ctx: PoiseContext<'a>,
    question: String,
    confirm_id: &str,
    abort_id: &str,
) -> Result<Option<PendingPurchase<'a>>, Error> {
    let buttons = vec![
        create_button("Let's do it!", confirm_id, false).style(ButtonStyle::Success),
        create_button("Nope!", abort_id, false).style(ButtonStyle::Danger),
    ];
    let reply = ctx
        .send(
            CreateReply::default()
                .content(question.clone())
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await?;

    let interaction = reply
        .message()
        .await?
        .await_component_interaction(ctx)
        .author_id(ctx.author().id)
        .timeout(CONFIRMATION_TIMEOUT)
        .await;

    let pending = PendingPurchase {
        ctx,
        reply,
        question,
    };
    match interaction {
        Some(interaction) if interaction.data.custom_id == confirm_id => Ok(Some(pending)),
        Some(_) => {
            pending.finish("Request was cancelled.").await?;
            Ok(None)
        }
        None => {
            pending
                .finish("Request timed out. Use the command again if needed.")
                .await?;
            Ok(None)
        }
    }
}

impl PendingPurchase<'_> {
    /// Adds the outcome to the question and removes the buttons.
    pub async fn finish(self, outcome: &str) -> Result<(), Error> {
        self.reply
            .edit(
                self.ctx,
                CreateReply::default()
                    .content(format!("{}\n\n**{outcome}**", self.question))
                    .components(Vec::new()),
            )
            .await?;
        Ok(())
    }
}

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
