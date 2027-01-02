use std::ops::RangeInclusive;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const SYSTEM_NAMES: [&str; 3] = ["Linux", "macOS", "Windows"];
const LETTERS_OUTSIDE_NAMES: [char; 10] = ['/', '\\', '*', ':', '%', '?', '<', '>', '|', '"'];
const PRINTABLE_ASCII: RangeInclusive<char> = ' '..='~';

pub(super) fn is_plain_name(text: &str) -> bool {
    let is_outside = |letter: char| {
        LETTERS_OUTSIDE_NAMES.contains(&letter) || !PRINTABLE_ASCII.contains(&letter)
    };
    !text.is_empty() && text.trim() == text && !text.ends_with('.') && !text.contains(is_outside)
}

pub(super) fn is_id(text: &str) -> bool {
    let is_allowed = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    text.split('-')
        .all(|word| !word.is_empty() && word.chars().all(is_allowed))
}

pub(super) fn is_variable_name(text: &str) -> bool {
    let is_allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    !text.is_empty()
        && !text.starts_with(|letter: char| letter.is_ascii_digit())
        && text.chars().all(is_allowed)
}

pub(super) fn is_source(text: &str) -> bool {
    if let Some(address) = text.strip_prefix("https://") {
        return is_address(address);
    }
    text.strip_prefix("observed: ").is_some_and(is_observation)
}

fn is_address(address: &str) -> bool {
    let host = address.split('/').next().unwrap_or_default();
    let is_allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    let is_label = |label: &str| !label.is_empty() && label.chars().all(is_allowed);
    host.contains('.') && host.split('.').all(is_label) && !address.contains(char::is_whitespace)
}

fn is_observation(text: &str) -> bool {
    let parts: Vec<&str> = text.split(", ").collect();
    let [program, system, date] = parts[..] else {
        return false;
    };
    names_a_version(program) && SYSTEM_NAMES.contains(&system) && is_date(date)
}

fn names_a_version(program: &str) -> bool {
    let Some((name, version)) = program.rsplit_once(' ') else {
        return false;
    };
    !name.trim().is_empty() && version.contains(|letter: char| letter.is_ascii_digit())
}

fn is_date(text: &str) -> bool {
    OffsetDateTime::parse(&format!("{text}T00:00:00Z"), &Rfc3339).is_ok()
}
