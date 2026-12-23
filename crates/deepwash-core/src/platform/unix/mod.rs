mod account;
mod elevation;
mod handles;
mod long_path;
mod metadata;
mod paths;
mod privacy;
mod raw_path;
mod space;
#[cfg(target_os = "macos")]
mod status;

pub(crate) use account::read_account_home;
pub use elevation::is_elevated_by_sudo;
pub(crate) use handles::{ANY_ENTRY, FOLDER};
pub(crate) use metadata::describe_open_file;
pub use metadata::{metadata, read_dir_meta};
pub use paths::{make_path_literal, resolve_path};
pub(crate) use privacy::{restrict_file_to_owner, restrict_folder_to_owner};
pub(crate) use raw_path::{decode_raw_path, encode_raw_path};
pub use space::free_space;
