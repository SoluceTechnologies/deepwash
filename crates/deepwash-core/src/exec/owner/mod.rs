mod afterwards;
mod answer;
mod ask;
mod at_work;
mod command_line;
mod environment;
mod error;
mod fits;
mod folders;
mod last_words;
mod offer;
mod output;
mod private_file;
mod private_folder;
#[cfg(windows)]
mod recycle_bin;
mod registered;
mod removal_again;
mod removal_answers;
mod removal_offer;
mod removal_question;
mod removals;
mod rights;
mod row;
mod rpm_simulation;
mod run;
mod still_installed;
#[cfg(windows)]
mod store;
mod system_program;
mod table;
mod tools;
mod unusable;
mod wait;

pub use at_work::list_commands_at_work;
pub use command_line::write_with_variables;
pub(super) use error::OwnerError;
pub use error::RightsError;
pub(crate) use fits::fits_what_was_shown;
pub(crate) use folders::{OwnerFolders, accepts_values_of, opens_system_folder};
#[cfg(all(test, target_os = "linux"))]
pub(super) use last_words::LastWords;
pub(crate) use offer::{NotOffered, OwnerOffer};
pub(crate) use removal_offer::{NoRemoval, Wanted};
pub use row::{Emptied, OwnerRow};
#[cfg(windows)]
pub(super) use run::Ran;
pub(super) use run::run_owner_command;
#[cfg(unix)]
pub(super) use system_program::SystemPrograms;
pub use table::find_row as find_owner_row;
pub use tools::OwnerTools;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start made-up programs of their own temporary folders"
)]
pub(crate) mod tests;
