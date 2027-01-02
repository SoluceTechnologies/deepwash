mod advice;
mod application_item;
mod asking;
mod awaiting;
mod bundles;
mod computer;
mod disk;
mod doubt;
mod findings;
mod font_caches;
mod gone;
mod guard;
mod judging;
mod leftover_guard;
mod leftover_items;
mod leftovers;
mod looking;
mod mentions;
mod neighbours;
mod objection;
mod package_files;
mod places;
mod provider;
mod remnant_items;
mod removal;
mod search;
mod services;
mod shared;
mod system_data;
mod verdict;
mod windows_applications;

pub use guard::UninstallGuard;
pub use leftovers::{
    LeftAlone, Leftover, LeftoverKind, Leftovers, Remnant, Remnants, ShownAgent, Tie, WhenItGoes,
    find_leftovers,
};
pub use places::{Place, list_places};
pub use provider::Uninstall;
pub use remnant_items::{LEFT_BY_WHAT_IS_GONE, is_left_by_what_is_gone};
pub use search::Search;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start made-up programs of their own temporary folders"
)]
mod tests;
