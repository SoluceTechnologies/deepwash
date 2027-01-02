mod answer;
mod ask;
mod at_work;
mod command_line;
mod entries;
mod environment;
mod error;
mod folders;
mod last_words;
mod offer;
mod output;
mod private_file;
#[cfg(windows)]
mod recycle_bin;
mod rights;
mod row;
mod run;
mod system_program;
mod table;
mod tools;
mod trust;
mod unusable;
mod wait;

pub use at_work::list_commands_at_work;
pub use command_line::write_with_variables;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use entries::tests::workshop as entries_fixtures;
pub use entries::{EntryAnswer, remove_as_the_administrator};
pub(super) use error::OwnerError;
pub use error::RightsError;
pub(crate) use folders::{OwnerFolders, opens_system_folder};
#[cfg(all(test, target_os = "linux"))]
pub(super) use last_words::LastWords;
pub(crate) use offer::{NotOffered, OwnerOffer};
pub use row::{Emptied, OwnerRow};
pub(super) use run::run_owner_command;
pub use table::find_row as find_owner_row;
pub use tools::OwnerTools;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start made-up programs of their own temporary folders"
)]
pub(crate) mod tests;
