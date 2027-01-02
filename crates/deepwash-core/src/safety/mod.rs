mod administrator;
mod checks;
mod cleared;
mod comparable_path;
mod contents;
mod disk_place;
mod engine;
mod environment;
mod error;
mod forbidden_folder;
mod force_permit;
mod forecast;
mod gate;
mod guard;
mod homes;
mod keep_list;
mod link_chain;
mod link_names;
mod location;
mod only_copies;
mod other_uninstaller;
mod own_file;
mod owner;
mod protected;
mod protection_forecast;
mod reach;
mod refusal;
mod sandbox;
mod spelling;
mod system;
mod unasked_mount;
mod volume_links;

pub use cleared::Cleared;
pub use engine::LiveState;
pub use error::GateError;
pub use forbidden_folder::Overlap;
pub use force_permit::ForcePermit;
pub use forecast::mark_refused_items;
pub use gate::Gate;
pub use guard::{Guard, SecondLook};
pub(crate) use link_chain::walk_through_links;
pub(crate) use location::{explain_read_error, resolve_existing_part};
pub(crate) use only_copies::{explain_an_only_copy, may_be_an_only_copy};
pub(crate) use protected::package_rows::{COMPULSORY_PART, Lock, NEEDED_FILES, NeededFile};
pub use protected::packages::{find_protected_package, find_protection};
pub(crate) use protected::packages::{fits, is_of_macos, mark_what_holds_deepwash};
pub(crate) use protection_forecast::ProtectionForecast;
pub(crate) use reach::{Reach, find_made_up_system};
pub use refusal::Refusal;
pub use system::System;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace a folder inside their own temporary folder"
)]
pub(crate) mod tests;
