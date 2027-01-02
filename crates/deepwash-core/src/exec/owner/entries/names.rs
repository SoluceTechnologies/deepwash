use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::UNIX_EPOCH;

use crate::model::FileIdentity;
use crate::sanitize::clean_text;

const LONGEST_FINGERPRINT: usize = 120;
const REFUSED_IN_A_NAME: [char; 4] = ['/', '\\', '{', '}'];

pub(in crate::exec::owner) fn is_plain_name(name: &str) -> bool {
    let is_a_folder_above = name.chars().all(|letter| letter == '.');
    !is_a_folder_above && !name.contains(REFUSED_IN_A_NAME) && clean_text(name.as_ref()) == name
}

pub(in crate::exec::owner) fn is_fingerprint(text: &str) -> bool {
    let is_allowed = |letter: char| letter.is_ascii_hexdigit() || letter == '-';
    !text.is_empty() && text.len() <= LONGEST_FINGERPRINT && text.chars().all(is_allowed)
}

pub(super) fn write_fingerprint(name: &str, identity: &FileIdentity) -> Option<String> {
    let created = identity.created?.duration_since(UNIX_EPOCH).ok()?;
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    Some(format!(
        "{:x}-{:x}-{:x}-{:x}",
        identity.volume,
        identity.file,
        created.as_nanos(),
        hasher.finish()
    ))
}
