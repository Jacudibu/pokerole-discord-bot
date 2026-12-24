pub mod creation;
pub mod deletion;
pub mod editing;
pub mod evolution;
pub mod experience;
pub mod gm_experience;
pub mod level;
pub mod limit_breaks;
pub mod new_player_help;
pub mod player_info;
pub mod post;
pub mod purchases;
pub mod retirement;
pub mod slots;
pub mod spar;
pub mod stat_editing;
pub mod stat_reset;
pub mod stats;
pub mod terastallization;

/// A character which something is about to happen to.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterRef {
    pub id: i64,
    pub name: String,
}
