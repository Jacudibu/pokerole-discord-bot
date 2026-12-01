use crate::shared::constants;

const MIN_SIZE: usize = 500;

pub fn split_long_messages(message: String) -> Vec<String> {
    split_long_messages_with_custom_max_length(message, constants::DISCORD_MESSAGE_LENGTH_LIMIT)
}

pub fn split_long_messages_with_custom_max_length(
    message: String,
    max_length: usize,
) -> Vec<String> {
    if message.len() < max_length {
        return vec![message];
    }

    let mut remaining = message.as_str();
    let mut result = Vec::default();
    while remaining.len() > max_length {
        let split_index = find_best_split_pos(remaining, max_length);
        let split = remaining.split_at(split_index);

        result.push(split.0.to_string());
        remaining = split.1.trim_start();
    }
    result.push(remaining.to_string());

    result
}

fn find_best_split_pos(message: &str, max_length: usize) -> usize {
    // The limit may fall inside a multi byte character, which can't be split.
    let max_length = message.floor_char_boundary(max_length);
    let split = &message[..max_length];
    if let Some(index) = split.rfind("\n# ") {
        if index > MIN_SIZE {
            return index;
        }
    }
    if let Some(index) = split.rfind("\n## ") {
        if index > MIN_SIZE {
            return index;
        }
    }
    if let Some(index) = split.rfind("\n### ") {
        if index > MIN_SIZE {
            return index;
        }
    }
    if let Some(index) = split.rfind("\n**") {
        return index;
    }
    if let Some(index) = split.rfind("\n\n") {
        return index;
    }
    if let Some(index) = split.rfind("\n- ") {
        return index;
    }
    if let Some(index) = split.rfind('\n') {
        return index;
    }

    max_length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_split_inside_a_character() {
        // The dash takes up bytes 3 to 5.
        let result = split_long_messages_with_custom_max_length("abc—def".to_string(), 4);

        assert_eq!(vec!["abc", "—d", "ef"], result);
    }
}
