mod answer;
mod ask;
mod at_work;
mod command_line;
mod environment;
mod error;
mod fixed;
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
mod table_of_tasks;
mod tools;
mod unusable;
mod wait;

pub use at_work::list_commands_at_work;
pub use command_line::write_with_variables;
pub(super) use error::OwnerError;
pub use error::RightsError;
pub(super) use fixed::{FixedCommand, REMOVE_CARGO_PACKAGE, REMOVE_DEBIAN_PACKAGE};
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
