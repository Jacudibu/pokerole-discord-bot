pub mod experience;
pub mod gm_experience;
pub mod new_player_help;
pub mod spar;
pub mod terastallization;

/// A character which something is about to happen to.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterRef {
    pub id: i64,
    pub name: String,
}
