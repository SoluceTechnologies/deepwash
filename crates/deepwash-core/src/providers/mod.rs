mod caches;
pub mod docker;
mod folder_reasons;
mod projects;

pub use caches::{ALSO_CHANGES, CacheGuard, Caches, HELD_ELSEWHERE, WHAT_GOES, read_rule_id};
#[cfg(target_os = "linux")]
pub(crate) use caches::{Trust, find_moved_data_folder};
pub use projects::{ProjectGuard, Projects, default_roots};
