//! Rendering of dice rolls. The rolls themselves live in [backend::dice].

use backend::dice::{DEFAULT_CRIT_DIE_COUNT, RollResult};

const CRIT: u8 = 6;
const FAIL_THRESHOLD: u8 = 3;

pub fn render_roll(result: &RollResult) -> String {
    let query = &result.query;
    let result_list = result
        .values
        .iter()
        .map(|x| {
            if query.sides == CRIT {
                if x == &CRIT {
                    return format!("**__{}__**", x);
                } else if x > &FAIL_THRESHOLD {
                    return format!("**{}**", x);
                }
            }

            x.to_string()
        })
        .collect::<Vec<String>>()
        .join(", ");

    let mut message = format!("{}d{}", query.amount, query.sides);

    if query.flat_addition > 0 {
        message.push_str(&format!(
            "+{} — {}+{} = {}",
            query.flat_addition, result_list, query.flat_addition, result.total
        ));
    } else {
        message.push_str(&format!(" — {}", result_list));
        if query.sides == 6 {
            let successes = result.success_count;
            let success_string = if successes == 0 {
                "Successes..."
            } else if successes >= 6 {
                "Successes!!"
            } else if successes >= 3 {
                "Successes!"
            } else if successes == 1 {
                "Success."
            } else {
                "Successes."
            };

            let crit_string = if result.is_critical_hit {
                " **(CRIT)**"
            } else {
                ""
            };

            message.push_str(&format!(
                "\n**{}** {}{}",
                successes, success_string, crit_string
            ));
        }
    }

    message
}

pub fn append_crit_stat_if_changed(message: &mut String, crit_6_count: u8) {
    if crit_6_count != DEFAULT_CRIT_DIE_COUNT {
        if crit_6_count > 0 {
            message.push_str(&format!(" | {crit_6_count}x6 required for crit"));
        } else {
            message.push_str(" | guaranteed critical hit");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend::dice::DiceQuery;

    fn render(sides: u8, flat_addition: u8, values: Vec<u8>) -> String {
        let query = DiceQuery::new(
            Some(values.len() as u8),
            Some(sides),
            Some(flat_addition),
            Some(DEFAULT_CRIT_DIE_COUNT),
        );
        render_roll(&query.evaluate(values))
    }

    #[test]
    fn renders_d6_successes() {
        assert_eq!(
            "3d6 — 2, **4**, **__6__**\n**2** Successes.",
            render(6, 0, vec![2, 4, 6])
        );
    }

    #[test]
    fn renders_critical_hit() {
        assert_eq!(
            "3d6 — **__6__**, **__6__**, **__6__**\n**3** Successes! **(CRIT)**",
            render(6, 0, vec![6, 6, 6])
        );
    }

    #[test]
    fn renders_flat_addition() {
        assert_eq!("2d8+3 — 5, 7+3 = 15", render(8, 3, vec![5, 7]));
    }
}
