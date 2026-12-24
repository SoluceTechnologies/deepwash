use std::ffi::OsStr;
use std::fmt::Write;

const ESCAPE_MARK: char = '%';
const ESCAPE_MARK_FOR_SHELLS: char = '+';
const PLAIN_IN_EVERY_SHELL: &str = "-_.:/";
const END_OF_CREDENTIALS: char = '@';
const END_OF_SCHEME: &str = "://";
const BEFORE_A_VALUE: [char; 4] = [' ', '=', '\'', '"'];
const HIDDEN_CREDENTIALS: &str = "***";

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

pub fn escape_text(text: &OsStr) -> String {
    let mut escaped = String::with_capacity(text.len());
    for chunk in text.as_encoded_bytes().utf8_chunks() {
        for character in chunk.valid().chars() {
            if character == ESCAPE_MARK || is_unsafe_to_display(character) {
                escape_bytes(
                    character.encode_utf8(&mut [0; 4]).as_bytes(),
                    ESCAPE_MARK,
                    &mut escaped,
                );
            } else {
                escaped.push(character);
            }
        }
        escape_bytes(chunk.invalid(), ESCAPE_MARK, &mut escaped);
    }
    escaped
}

pub fn escape_for_shells(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_alphanumeric() || PLAIN_IN_EVERY_SHELL.contains(character) {
            escaped.push(character);
        } else {
            escape_bytes(
                character.encode_utf8(&mut [0; 4]).as_bytes(),
                ESCAPE_MARK_FOR_SHELLS,
                &mut escaped,
            );
        }
    }
    escaped
}

pub fn hide_credentials(text: &str) -> String {
    let parts = text.rsplit_once(END_OF_CREDENTIALS);
    let Some((before, server)) = parts.filter(|(before, _)| before.contains(':')) else {
        return text.into();
    };
    let (head, tail) = before.split_at(before.find(':').unwrap_or_default());
    let kept = if tail.starts_with(END_OF_SCHEME) {
        head.len() + END_OF_SCHEME.len()
    } else {
        head.rfind(BEFORE_A_VALUE).map_or(0, |index| index + 1)
    };
    let kept = &before[..kept];
    format!("{kept}{HIDDEN_CREDENTIALS}{END_OF_CREDENTIALS}{server}")
}

fn escape_bytes(bytes: &[u8], mark: char, escaped: &mut String) {
    for byte in bytes {
        let _ = write!(escaped, "{mark}{byte:02X}");
    }
}

fn is_unsafe_to_display(character: char) -> bool {
    let overrides_text_direction =
        matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    character.is_control() || overrides_text_direction
}

#[cfg(test)]
mod tests;
