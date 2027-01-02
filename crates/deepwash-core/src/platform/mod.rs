mod account_entry;
#[cfg(any(target_os = "macos", test))]
mod bulk_listing;
mod dirs;
mod error;
mod last_change;
mod metadata;
mod mounts;
mod online_only;
mod ordinary_file;
mod paths;
#[cfg(test)]
pub(crate) mod questions;
mod raw_path;
mod running_programs;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use self::linux as system;
#[cfg(target_os = "macos")]
use self::macos as system;
#[cfg(windows)]
use self::windows as system;

pub(crate) use account_entry::AccountEntry;
pub use dirs::Dirs;
pub(crate) use dirs::VariableLookup;
pub use error::PlatformError;
pub(crate) use last_change::find_date_that_no_program_sets;
pub use metadata::{DirEntryMeta, Kind, Meta};
pub(crate) use mounts::MountedThere;
pub use mounts::Mounts;
pub(crate) use online_only::is_online_only;
pub(crate) use ordinary_file::open_ordinary_file;
pub(crate) use paths::read_path_from_output;
pub(crate) use raw_path::RawPath;
pub(crate) use running_programs::RunningPrograms;
#[cfg(test)]
pub(crate) use running_programs::tests::named::MadeUpProgram;
pub use system::read_dir_meta;
#[cfg(target_os = "linux")]
pub(crate) use system::write_local_time;
pub(crate) use system::{
    can_be_a_socket_address, locate_download_folders, normalize_for_comparison, resolve_path,
};

#[cfg(target_os = "macos")]
pub(crate) use system::{gives_rights_beyond_its_mode, is_held_by_the_system};

#[cfg(unix)]
pub use self::unix::{
    forget_typed_input, free_space, give_terminal_back, is_elevated, is_elevated_by_sudo,
    is_root_user, is_terminal_gone, metadata, read_elevation, remember_terminal, total_space,
};
#[cfg(windows)]
pub use self::windows::{
    forget_typed_input, free_space, give_terminal_back, is_elevated, is_elevated_by_sudo,
    is_root_user, is_terminal_gone, metadata, read_elevation, remember_terminal, total_space,
};

#[cfg(unix)]
pub(crate) use self::unix::{
    ANY_ENTRY, FOLDER, can_hold_my_cache, decode_raw_path, describe_open_file, encode_raw_path,
    make_path_literal, read_account_entry, read_account_home, restrict_file_to_owner,
    restrict_folder_to_owner,
};
#[cfg(windows)]
pub(crate) use self::windows::{
    BinContents, Job, can_hold_my_cache, decode_raw_path, describe_open_file, encode_raw_path,
    find_recycle_bin, find_system_folder, is_a_file_of_the_system, list_open_folder,
    make_path_literal, measure_recycle_bin, open_inside, read_account_home, reopen,
    restrict_file_to_owner, restrict_folder_to_owner, run_with_the_shell,
};

#[cfg(test)]
mod tests;
