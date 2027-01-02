pub mod analyze;
mod caches;
pub mod docker;
mod folder_reasons;
mod installers;
mod privacy_of_macos;
mod projects;
mod remote_way;
pub mod uninstall;
mod upkeep;

pub use caches::{
    ALSO_CHANGES, COMMAND, CacheGuard, Caches, HELD_ELSEWHERE, NO_RULE_KNOWS_THEM, PATH, WHAT_GOES,
    is_unknown_folder, read_rule_id,
};
#[cfg(target_os = "linux")]
pub(crate) use caches::{Trust, find_moved_data_folder};
pub use installers::{
    HOW_TO_REMOVE_FOR_GOOD, InstallerGuard, Installers, LEAST_AGE_DAYS, list_download_folders,
};
pub use projects::{DefaultRoots, ProjectGuard, Projects, find_default_roots};
pub use upkeep::{
    ANSWER, CHANGES, FOUND, SHOWS_MORE, SOURCE, Upkeep, UpkeepGuard, Usefulness, WHY,
    find_upkeep_detail, is_upkeep_report, rank_upkeep, read_need,
};
