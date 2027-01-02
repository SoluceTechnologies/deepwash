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
mod link_chain;
mod link_names;
mod location;
mod only_copies;
mod owner;
mod protected;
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
pub use refusal::Refusal;
pub use system::System;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace a folder inside their own temporary folder"
)]
pub(crate) mod tests;
