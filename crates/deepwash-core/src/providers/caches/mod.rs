mod command_item;
mod commands;
mod doubt;
mod guard;
mod item;
mod listing;
mod locate;
mod mounted;
mod moved_folders;
mod objection;
mod offer;
mod places;
mod proof;
mod provider;
mod spots;
mod surroundings;
mod survey;
mod trash_contents;
mod versions;

pub use command_item::{ALSO_CHANGES, HELD_ELSEWHERE, WHAT_GOES};
pub use guard::CacheGuard;
pub use item::read_rule_id;
#[cfg(target_os = "linux")]
pub(crate) use moved_folders::{Trust, find_moved_data_folder};
pub use provider::Caches;
pub(super) use surroundings::{Disk, RealDisk};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build caches, links and versions in their own temporary folders"
)]
mod tests;
