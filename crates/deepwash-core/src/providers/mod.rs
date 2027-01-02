mod caches;
pub mod docker;
mod folder_reasons;
mod projects;

#[cfg(target_os = "linux")]
pub(crate) use caches::find_trusted_data_folder;
pub use caches::{ALSO_CHANGES, CacheGuard, Caches, HELD_ELSEWHERE, WHAT_GOES, read_rule_id};
pub use projects::{ProjectGuard, Projects, default_roots};
