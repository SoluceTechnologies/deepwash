use super::Version;

pub(crate) const NEWEST_VERSIONS: &str =
    "https://api.github.com/repos/SoluceTechnologies/deepwash/tags?per_page=100";
pub const PROJECT: &str = "https://github.com/SoluceTechnologies/deepwash";

pub fn locate_page_of(version: &Version) -> String {
    format!("{PROJECT}/releases/tag/{version}")
}
