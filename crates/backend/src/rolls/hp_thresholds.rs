//! Die count of Reversal and other moves which depend on the user's missing HP.

/// The lowest current HP at which a Pokémon still gets 1, 2, 3 and 4 dice, in that order.
/// Anything below the last one gets 5 dice. Each step is a fifth of the max HP, rounded up.
pub fn hp_thresholds(max_hp: u8) -> [u8; 4] {
    let segment_size = max_hp as f32 * 0.2;
    [
        (segment_size * 4.0).ceil() as u8,
        (segment_size * 3.0).ceil() as u8,
        (segment_size * 2.0).ceil() as u8,
        (segment_size * 1.0).ceil() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_max_hp_into_fifths() {
        assert_eq!([8, 6, 4, 2], hp_thresholds(10));
    }

    #[test]
    fn rounds_thresholds_up() {
        assert_eq!([6, 5, 3, 2], hp_thresholds(7));
    }
}
