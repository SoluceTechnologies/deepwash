use serde::Deserialize;

use super::Version;

#[derive(Deserialize)]
struct Tag {
    name: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "the answer names no version of Deepwash. A proxy or a login page of your network may have answered instead"
)]
pub struct NotUnderstood;

pub fn choose_newest(answer: &[u8], installed: &Version) -> Result<Version, NotUnderstood> {
    let tags: Vec<Tag> = serde_json::from_slice(answer).map_err(|_| NotUnderstood)?;
    let versions = tags.iter().filter_map(|tag| Version::read(&tag.name));
    let offered = versions.filter(|version| installed.is_a_beta() || !version.is_a_beta());
    offered.max().ok_or(NotUnderstood)
}
