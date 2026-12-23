//! The stat editor: spend the remaining stat points of a character with buttons.
//! The point logic lives in [backend::character::stat_editing], this only turns clicks into calls
//! and the results into messages.
//!
//! The editor is opened by the `ce_initialize_...` buttons of the character sheet.

use super::FrameworkContext;
use crate::Error;
use crate::character_post::{stats_form_of_species, update_character_post_with_serenity_context};
use crate::character_stats::GenericCharacterStats;
use crate::data::Data;
use crate::emoji::get_character_emoji;
use crate::game_data_lookup::GameDataLookup;
use backend::actor::Actor;
use backend::character::stat_editing::{
    self, CombatLimits, SpeciesInfo, StatChange, StatEditError, StatEditView,
};
use backend::character::stats::{Stat, StatKind, StatLimits};
use game_data::GameData;
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage, ReactionType,
};

const CUSTOM_ID_PREFIX: &str = "ce_";
const UNKNOWN_BUTTON_MESSAGE: &str = "Seems like you are either trying to do something that's not yet implemented or that you are doing something fishy. Mhhhm~";
const NOT_OWNER_MESSAGE: &str = "You don't seem to own this character. No touchies! *hiss*";
const OUTDATED_EDIT_MESSAGE: &str = "Your character changed while you were editing, so these stats cannot be applied anymore. Please start a new edit.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatEditorButton {
    /// Opens the editor, found on the character sheet.
    Initialize {
        character_id: i64,
        kind: StatKind,
    },
    Change {
        character_id: i64,
        stat: Stat,
        change: StatChange,
    },
    Apply {
        character_id: i64,
        kind: StatKind,
    },
    Cancel {
        character_id: i64,
    },
}

impl StatEditorButton {
    pub fn custom_id(&self) -> String {
        match self {
            StatEditorButton::Initialize { character_id, kind } => {
                format!("ce_initialize_{}_{character_id}", kind_name(*kind))
            }
            StatEditorButton::Change {
                character_id,
                stat,
                change,
            } => {
                let change = match change {
                    StatChange::Add => "add",
                    StatChange::Subtract => "subtract",
                };
                format!(
                    "ce_edit-stat_{character_id}_{change}_{}",
                    stat.name().to_lowercase()
                )
            }
            StatEditorButton::Apply { character_id, kind } => {
                format!("ce_edit-stat_{character_id}_apply-{}", kind_name(*kind))
            }
            StatEditorButton::Cancel { character_id } => {
                format!("ce_edit-stat_{character_id}_cancel")
            }
        }
    }

    pub fn parse(custom_id: &str) -> Option<Self> {
        let parts: Vec<&str> = custom_id.split('_').collect();
        match parts[..] {
            ["ce", "initialize", kind, id] => Some(StatEditorButton::Initialize {
                character_id: id.parse().ok()?,
                kind: parse_kind(kind)?,
            }),
            ["ce", "edit-stat", id, "add", stat] => Some(StatEditorButton::Change {
                character_id: id.parse().ok()?,
                stat: parse_stat(stat)?,
                change: StatChange::Add,
            }),
            ["ce", "edit-stat", id, "subtract", stat] => Some(StatEditorButton::Change {
                character_id: id.parse().ok()?,
                stat: parse_stat(stat)?,
                change: StatChange::Subtract,
            }),
            ["ce", "edit-stat", id, "apply-combat"] => Some(StatEditorButton::Apply {
                character_id: id.parse().ok()?,
                kind: StatKind::Combat,
            }),
            ["ce", "edit-stat", id, "apply-social"] => Some(StatEditorButton::Apply {
                character_id: id.parse().ok()?,
                kind: StatKind::Social,
            }),
            ["ce", "edit-stat", id, "cancel"] => Some(StatEditorButton::Cancel {
                character_id: id.parse().ok()?,
            }),
            _ => None,
        }
    }
}

fn kind_name(kind: StatKind) -> &'static str {
    match kind {
        StatKind::Combat => "combat",
        StatKind::Social => "social",
    }
}

fn parse_kind(name: &str) -> Option<StatKind> {
    match name {
        "combat" => Some(StatKind::Combat),
        "social" => Some(StatKind::Social),
        _ => None,
    }
}

fn parse_stat(name: &str) -> Option<Stat> {
    Stat::COMBAT
        .into_iter()
        .chain(Stat::SOCIAL)
        .find(|stat| stat.name().eq_ignore_ascii_case(name))
}

pub fn is_stat_editor(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && interaction.data.custom_id.starts_with(CUSTOM_ID_PREFIX)
}

pub async fn handle(
    framework: FrameworkContext<'_>,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let ctx = framework.serenity_context;
    let data = framework.user_data;

    let Some(button) = StatEditorButton::parse(&interaction.data.custom_id) else {
        return reply_privately(ctx, interaction, UNKNOWN_BUTTON_MESSAGE).await;
    };

    let actor = Actor {
        user_id: interaction.user.id.get() as i64,
        is_gm: false,
    };
    let game_data = data
        .game
        .get_by_interaction(&interaction, &data.database)
        .await;

    match run(button, ctx, data, game_data, &actor).await {
        Ok(response) => {
            interaction.create_response(ctx, response).await?;

            if let StatEditorButton::Apply { character_id, .. } = button {
                update_character_post_with_serenity_context(
                    ctx,
                    interaction.guild_id,
                    Some(interaction.channel_id),
                    interaction.user.id,
                    data,
                    character_id,
                )
                .await;
            }
            Ok(())
        }
        Err(StatEditError::Database(e)) => Err(e.into()),
        Err(e) => reply_privately(ctx, interaction, &error_message(&e)).await,
    }
}

/// Does what the button asks for and builds the answer to the click.
async fn run(
    button: StatEditorButton,
    ctx: &Context,
    data: &Data,
    game_data: &GameData,
    actor: &Actor,
) -> Result<CreateInteractionResponse, StatEditError> {
    let limits = |level: i64, species: &SpeciesInfo| combat_limits(game_data, level, species);

    Ok(match button {
        StatEditorButton::Initialize { character_id, kind } => {
            let view =
                stat_editing::start(&data.database, actor, character_id, kind, limits).await?;
            let message = overview_message(ctx, data, game_data, &view).await;
            CreateInteractionResponse::Message(message.ephemeral(true))
        }
        StatEditorButton::Change {
            character_id,
            stat,
            change,
        } => {
            let view = stat_editing::change_stat(
                &data.database,
                actor,
                character_id,
                stat,
                change,
                limits,
            )
            .await?;
            let message = overview_message(ctx, data, game_data, &view).await;
            CreateInteractionResponse::UpdateMessage(message)
        }
        StatEditorButton::Apply { character_id, kind } => {
            stat_editing::apply(&data.database, actor, character_id, kind, limits).await?;
            closing_message("Successfully applied your stats.")
        }
        StatEditorButton::Cancel { character_id } => {
            stat_editing::cancel(&data.database, actor, character_id).await?;
            closing_message("Operation cancelled.")
        }
    })
}

/// Replaces the editor with a text, so the buttons cannot be used anymore.
fn closing_message(content: &str) -> CreateInteractionResponse {
    CreateInteractionResponse::UpdateMessage(
        CreateInteractionResponseMessage::new()
            .content(content)
            .components(Vec::new()),
    )
}

async fn reply_privately(
    ctx: &Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .content(content),
            ),
        )
        .await?;
    Ok(())
}

fn error_message(error: &StatEditError) -> String {
    match error {
        StatEditError::CharacterNotFound => {
            "Unable to find this character. Maybe it has been retired?".to_string()
        }
        StatEditError::NotYourCharacter => NOT_OWNER_MESSAGE.to_string(),
        StatEditError::NoPointsToSpend { kind } => format!(
            "This character doesn't seem to have any remaining {} stat points.",
            kind_name(*kind)
        ),
        StatEditError::NoPointsLeft => {
            "Seems like you don't have any remaining stat points!".to_string()
        }
        StatEditError::LimitBreakTooExpensive {
            required,
            available,
        } => format!(
            "Cannot apply limit break: You'd need {required} points, but only got {available}."
        ),
        StatEditError::AtSpeciesMinimum { stat } => format!(
            "Unable to reduce your {stat} any further. That's the lowest your species can go."
        ),
        StatEditError::AssignedPointsCannotBeRemoved { stat } => format!(
            "Unable to reduce your {stat} any further. You cannot remove stat points which you've previously assigned."
        ),
        StatEditError::Outdated => OUTDATED_EDIT_MESSAGE.to_string(),
        StatEditError::Database(_) => "Something went wrong, please try again.".to_string(),
    }
}

fn stat_limits(min: u8, max: u8) -> StatLimits {
    StatLimits {
        min: i64::from(min),
        max: i64::from(max),
    }
}

/// The backend asks for these, as they depend on the level of the character.
fn combat_limits(game_data: &GameData, level: i64, species: &SpeciesInfo) -> CombatLimits {
    let form = stats_form_of_species(
        game_data,
        species.species_api_id,
        level,
        species.species_override_for_stats,
    );
    CombatLimits {
        strength: stat_limits(form.strength.min, form.strength.max),
        dexterity: stat_limits(form.dexterity.min, form.dexterity.max),
        vitality: stat_limits(form.vitality.min, form.vitality.max),
        special: stat_limits(form.special.min, form.special.max),
        insight: stat_limits(form.insight.min, form.insight.max),
    }
}

/// The table with the edited stats.
fn render_table(game_data: &GameData, view: &StatEditView) -> String {
    let edited = |stat: Stat| view.stats.get(stat).edited;

    let stats = match view.stats.kind {
        StatKind::Combat => {
            let form = stats_form_of_species(
                game_data,
                view.species.species_api_id,
                view.level,
                view.species.species_override_for_stats,
            );
            let [strength, dexterity, vitality, special, insight] = Stat::COMBAT.map(edited);
            GenericCharacterStats::from_combat(
                form, strength, dexterity, vitality, special, insight,
            )
        }
        StatKind::Social => {
            let [tough, cool, beauty, cute, clever] = Stat::SOCIAL.map(edited);
            GenericCharacterStats::from_social(tough, cool, beauty, cute, clever)
        }
    };
    stats.build_string()
}

fn render_overview(
    emoji: &str,
    name: &str,
    table: &str,
    remaining_points: i64,
    limit_break_costs: &[(Stat, i64)],
) -> String {
    let all_at_once = if remaining_points > 1 {
        "\n*(You don't have to apply them all at once!)*"
    } else {
        ""
    };
    let limit_break = render_limit_break_costs(limit_break_costs);

    format!(
        "### {emoji}{name}\n```\n{table}```\n{remaining_points} Remaining Points.{all_at_once}{limit_break}"
    )
}

/// The stats are only listed if their costs differ.
fn render_limit_break_costs(costs: &[(Stat, i64)]) -> String {
    let Some((_, first)) = costs.first() else {
        return String::new();
    };
    if costs.iter().all(|(_, cost)| cost == first) {
        return format!("\nLimit breaking would cost you {first}.");
    }

    let costs: Vec<String> = costs
        .iter()
        .map(|(stat, cost)| format!("{cost} for {stat}"))
        .collect();
    format!("\nLimit breaking would cost you {}.", costs.join(", "))
}

async fn overview_message(
    ctx: &Context,
    data: &Data,
    game_data: &GameData,
    view: &StatEditView,
) -> CreateInteractionResponseMessage {
    let emoji = get_character_emoji(ctx, data, view.character_id)
        .await
        .unwrap_or_default();
    let content = render_overview(
        &emoji,
        &view.character_name,
        &render_table(game_data, view),
        view.remaining_points,
        &view.stats.limit_break_costs(view.limit_break_rule),
    );

    CreateInteractionResponseMessage::new()
        .content(content)
        .components(stat_buttons(view.character_id, view.stats.kind))
}

fn stat_buttons(character_id: i64, kind: StatKind) -> Vec<CreateActionRow> {
    let labels = match kind {
        StatKind::Combat => ["STR", "DEX", "VIT", "SPE", "INS"],
        StatKind::Social => ["Tough", "Cool", "Beauty", "Cute", "Clever"],
    };
    let row = |change: StatChange, sign: &str, style: ButtonStyle| {
        CreateActionRow::Buttons(
            kind.stats()
                .into_iter()
                .zip(labels)
                .map(|(stat, label)| {
                    let button = StatEditorButton::Change {
                        character_id,
                        stat,
                        change,
                    };
                    CreateButton::new(button.custom_id())
                        .label(format!("{sign}{label}"))
                        .style(style)
                })
                .collect(),
        )
    };

    vec![
        row(StatChange::Add, "+", ButtonStyle::Success),
        row(StatChange::Subtract, "-", ButtonStyle::Danger),
        CreateActionRow::Buttons(vec![
            CreateButton::new(StatEditorButton::Apply { character_id, kind }.custom_id())
                .label("Apply")
                .emoji(ReactionType::Unicode("✔️".to_string()))
                .style(ButtonStyle::Primary),
            CreateButton::new(StatEditorButton::Cancel { character_id }.custom_id())
                .label("Cancel")
                .emoji(ReactionType::Unicode("❌".to_string()))
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ids_keep_their_format() {
        // Buttons on old messages still use these.
        let cases = [
            (
                StatEditorButton::Initialize {
                    character_id: 7,
                    kind: StatKind::Combat,
                },
                "ce_initialize_combat_7",
            ),
            (
                StatEditorButton::Initialize {
                    character_id: 7,
                    kind: StatKind::Social,
                },
                "ce_initialize_social_7",
            ),
            (
                StatEditorButton::Change {
                    character_id: 7,
                    stat: Stat::Strength,
                    change: StatChange::Add,
                },
                "ce_edit-stat_7_add_strength",
            ),
            (
                StatEditorButton::Change {
                    character_id: 7,
                    stat: Stat::Clever,
                    change: StatChange::Subtract,
                },
                "ce_edit-stat_7_subtract_clever",
            ),
            (
                StatEditorButton::Apply {
                    character_id: 7,
                    kind: StatKind::Combat,
                },
                "ce_edit-stat_7_apply-combat",
            ),
            (
                StatEditorButton::Apply {
                    character_id: 7,
                    kind: StatKind::Social,
                },
                "ce_edit-stat_7_apply-social",
            ),
            (
                StatEditorButton::Cancel { character_id: 7 },
                "ce_edit-stat_7_cancel",
            ),
        ];

        for (button, id) in cases {
            assert_eq!(id, button.custom_id());
            assert_eq!(Some(button), StatEditorButton::parse(id));
        }
    }

    #[test]
    fn every_stat_button_roundtrips() {
        for kind in [StatKind::Combat, StatKind::Social] {
            for stat in kind.stats() {
                for change in [StatChange::Add, StatChange::Subtract] {
                    let button = StatEditorButton::Change {
                        character_id: 123,
                        stat,
                        change,
                    };
                    assert_eq!(Some(button), StatEditorButton::parse(&button.custom_id()));
                }
            }
        }
    }

    #[test]
    fn broken_custom_ids_are_not_parsed() {
        for id in [
            "ce_",
            "ce_edit-stat",
            "ce_edit-stat_x_cancel",
            "ce_edit-stat_7_add_unknown",
            "ce_edit-stat_7_multiply_strength",
            "ce_edit-stat_7_apply-other",
            "ce_edit-stat_7_cancel_extra",
            "ce_initialize_other_1",
            "ce_initialize_combat",
            "ce_something_7",
            "roll-dice_1d6+0",
        ] {
            assert_eq!(None, StatEditorButton::parse(id), "{id}");
        }
    }

    #[test]
    fn overview_shows_points_and_limit_breaks() {
        assert_eq!(
            "### :cat:Ash\n```\ntable\n```\n3 Remaining Points.\n*(You don't have to apply them all at once!)*",
            render_overview(":cat:", "Ash", "table\n", 3, &[])
        );
        assert_eq!(
            "### Ash\n```\ntable\n```\n1 Remaining Points.\nLimit breaking would cost you 4.",
            render_overview("", "Ash", "table\n", 1, &[(Stat::Strength, 4)])
        );
    }

    #[test]
    fn different_limit_break_costs_are_listed_per_stat() {
        assert_eq!(
            "\nLimit breaking would cost you 3.",
            render_limit_break_costs(&[(Stat::Strength, 3), (Stat::Dexterity, 3)])
        );
        assert_eq!(
            "\nLimit breaking would cost you 3 for Strength, 2 for Dexterity.",
            render_limit_break_costs(&[(Stat::Strength, 3), (Stat::Dexterity, 2)])
        );
    }

    #[test]
    fn errors_are_explained() {
        assert_eq!(
            "Cannot apply limit break: You'd need 3 points, but only got 1.",
            error_message(&StatEditError::LimitBreakTooExpensive {
                required: 3,
                available: 1
            })
        );
        assert_eq!(
            "This character doesn't seem to have any remaining social stat points.",
            error_message(&StatEditError::NoPointsToSpend {
                kind: StatKind::Social
            })
        );
        assert_eq!(
            "Unable to reduce your Strength any further. That's the lowest your species can go.",
            error_message(&StatEditError::AtSpeciesMinimum {
                stat: Stat::Strength
            })
        );
    }
}
