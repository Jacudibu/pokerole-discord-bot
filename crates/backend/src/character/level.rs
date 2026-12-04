//! How a character's total experience translates into levels.

pub fn calculate_level_from_experience(experience: i64) -> i64 {
    experience / 100 + 1
}

/// The experience gained within the current level.
pub fn calculate_current_experience(experience: i64) -> i64 {
    experience % 100
}
