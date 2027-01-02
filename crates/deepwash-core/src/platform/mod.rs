mod account_entry;
#[cfg(any(not(target_os = "linux"), test))]
mod battery_values;
#[cfg(any(target_os = "macos", test))]
mod bulk_listing;
mod dirs;
mod disks;
mod error;
mod installed_programs;
#[cfg(any(unix, test))]
mod keeper;
#[cfg(any(target_os = "linux", test))]
mod kernel_files;
mod last_change;
#[cfg(any(windows, test))]
mod lettered_disks;
mod metadata;
#[cfg(any(target_os = "macos", test))]
mod mounted_volumes;
mod mounts;
mod network_counter;
mod online_only;
mod ordinary_file;
mod paths;
#[cfg(test)]
pub(crate) mod questions;
mod raw_path;
mod running_programs;
mod served_mount;
#[cfg(any(unix, test))]
mod temperatures;
#[cfg(not(target_os = "linux"))]
mod without_kernel_files;
#[cfg(not(windows))]
mod without_registry;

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
pub(crate) use dirs::{OWN_FOLDER_NAME, VariableLookup};
pub(crate) use disks::{DiskList, DiskMount, Space, measure_space};
pub use error::PlatformError;
#[cfg(any(test, windows))]
pub(crate) use installed_programs::RunningProgram;
pub(crate) use installed_programs::{RegistrySubkey, RegistryValue, StorePackage};
pub(crate) use last_change::find_date_that_no_program_sets;
pub use metadata::{DirEntryMeta, Kind, Meta};
#[cfg(test)]
pub(crate) use mounts::Mount;
pub(crate) use mounts::MountedThere;
pub use mounts::Mounts;
pub(crate) use network_counter::NetworkCounter;
pub(crate) use online_only::is_online_only;
pub(crate) use ordinary_file::open_ordinary_file;
pub(crate) use paths::read_path_from_output;
pub(crate) use raw_path::RawPath;
#[cfg(test)]
pub(crate) use running_programs::tests::named::MadeUpProgram;
pub(crate) use running_programs::{RunningPrograms, WaitingProgram};
pub(crate) use served_mount::ServedMount;
#[cfg(not(target_os = "linux"))]
pub(crate) use served_mount::read_served_mounts;
pub use system::read_dir_meta;
#[cfg(target_os = "linux")]
pub(crate) use system::read_served_mounts;
#[cfg(target_os = "linux")]
pub(crate) use system::write_local_time;
pub(crate) use system::{
    GraphicsReader, SensorReader, can_be_a_socket_address, locate_download_folders,
    normalize_for_comparison, read_battery, read_disk_activity, read_disks, read_load,
    read_network_counters, resolve_path,
};

#[cfg(windows)]
pub(crate) use self::windows::{
    is_root_on_a_server, list_registry_values, read_registry, read_store_packages,
};
#[cfg(not(windows))]
pub(crate) use without_registry::{
    find_windows_folder, is_root_on_a_server, list_registry_values, read_registry,
    read_store_packages,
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
    find_account_number, has_administrator_rights, make_path_literal, read_account_entry,
    read_account_home, read_login_shells, restrict_file_to_owner, restrict_folder_to_owner,
};
#[cfg(windows)]
pub(crate) use self::windows::{
    BinContents, Job, borrow_handle, can_hold_my_cache, decode_raw_path, describe_open_file,
    encode_raw_path, find_account_number, find_program_folders, find_recycle_bin,
    find_windows_folder, has_administrator_rights, is_a_file_of_the_system, list_open_folder,
    list_running_programs, make_path_literal, measure_recycle_bin, open_inside, read_account_home,
    read_login_shells, read_product_name, reopen, restrict_file_to_owner, restrict_folder_to_owner,
    run_with_the_shell,
};

#[cfg(test)]
mod tests;
