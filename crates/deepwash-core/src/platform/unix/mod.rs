mod account;
mod elevation;
mod handles;
mod keyboard;
mod load;
#[cfg(target_os = "linux")]
mod local_time;
mod long_path;
mod metadata;
mod moments;
mod one_by_one;
mod paths;
mod privacy;
mod raw_path;
mod space;
#[cfg(target_os = "macos")]
mod status;

pub(crate) use account::{read_account_entry, read_account_home, read_login_shells};
pub(crate) use elevation::find_account_number;
pub(crate) use elevation::has_administrator_rights;
pub use elevation::{is_elevated, is_elevated_by_sudo, is_root_user, read_elevation};
pub(crate) use handles::{ANY_ENTRY, FOLDER};
pub use keyboard::{forget_typed_input, give_terminal_back, is_terminal_gone, remember_terminal};
pub use load::read_load;
#[cfg(target_os = "linux")]
pub use local_time::write_local_time;
pub use long_path::{is_too_long_for_one_call, list_folder_in_steps};
#[cfg(target_os = "linux")]
pub use metadata::describe;
pub use metadata::metadata;
#[cfg(target_os = "macos")]
pub use metadata::{BLOCK_BYTES, is_my_identifier, keep_recorded_creation};
pub(crate) use metadata::{can_hold_my_cache, describe_open_file};
#[cfg(target_os = "macos")]
pub use moments::to_system_time;
#[cfg(target_os = "macos")]
pub use one_by_one::{describe_inside, list_one_by_one};
pub use paths::{can_be_a_socket_address, make_path_literal, resolve_path};
pub(crate) use privacy::{restrict_file_to_owner, restrict_folder_to_owner};
pub(crate) use raw_path::{decode_raw_path, encode_raw_path};
pub use space::{free_space, total_space};
