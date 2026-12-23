use std::ffi::OsStr;

pub fn clean_text(text: &OsStr) -> String {
    text.to_string_lossy()
        .chars()
        .map(|character| {
            if is_unsafe_to_display(character) {
                char::REPLACEMENT_CHARACTER
            } else {
                character
            }
        })
        .collect()
}

fn is_unsafe_to_display(character: char) -> bool {
    let overrides_text_direction =
        matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    character.is_control() || overrides_text_direction
}

#[cfg(test)]
mod tests;
