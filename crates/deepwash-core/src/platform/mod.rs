mod dirs;
mod error;
mod metadata;
mod mounts;
mod paths;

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

pub use dirs::Dirs;
pub use error::PlatformError;
pub use metadata::{DirEntryMeta, Kind, Meta};
pub use mounts::Mounts;

#[cfg(test)]
pub(crate) use mounts::Mount;

#[cfg(unix)]
pub use self::unix::{free_space, is_elevated_by_sudo, metadata, read_dir_meta};
#[cfg(windows)]
pub use self::windows::{free_space, is_elevated_by_sudo, metadata, read_dir_meta};

#[cfg(test)]
mod tests;
