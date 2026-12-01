//! Lists of target names, such as "Ash, Misty, Brock".

use rand::{Rng, RngExt};

pub fn split_csv(csv: &str) -> Vec<String> {
    csv.split(',').map(|x| x.trim().to_string()).collect()
}

/// Picks up to `amount` of the targets, in random order.
pub fn pick_random(mut targets: Vec<String>, amount: usize, rng: &mut impl Rng) -> Vec<String> {
    let mut result = Vec::new();
    while result.len() < amount && !targets.is_empty() {
        let index = rng.random_range(0..targets.len());
        result.push(targets.remove(index));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_trims() {
        assert_eq!(vec!["Ash", "Misty"], split_csv(" Ash ,Misty"));
    }

    #[test]
    fn picks_each_target_at_most_once() {
        let targets = split_csv("a,b,c");

        let mut picked = pick_random(targets.clone(), 5, &mut rand::rng());
        picked.sort();

        assert_eq!(targets, picked);
        assert_eq!(2, pick_random(targets, 2, &mut rand::rng()).len());
    }
}
