use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::platform::resolve_path;

#[cfg(unix)]
const FOLDERS: [&str; 4] = ["usr/bin", "usr/sbin", "bin", "sbin"];

#[cfg(unix)]
const PLACES_OF_PROGRAMS: [&str; 3] = ["usr", "bin", "sbin"];

#[derive(Debug, Clone)]
pub(in crate::exec) struct SystemPrograms {
    pub root: PathBuf,
    #[cfg(unix)]
    pub administrator: u32,
}

#[cfg(unix)]
impl SystemPrograms {
    pub fn of_this_computer() -> Self {
        Self {
            root: PathBuf::from("/"),
            administrator: 0,
        }
    }

    pub fn in_folder(root: &Path) -> Self {
        Self {
            root: resolve_path(root).unwrap_or_else(|_| root.to_path_buf()),
            administrator: rustix::process::geteuid().as_raw(),
        }
    }

    pub fn write_search_path(&self) -> OsString {
        let folders = FOLDERS.iter().map(|folder| self.root.join(folder));
        env::join_paths(folders).unwrap_or_default()
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let folders = FOLDERS.iter().map(|folder| self.root.join(folder));
        let mut files = folders.map(|folder| folder.join(name));
        files.find(|file| {
            crate::exec::probe::is_executable(file)
                && self.find_what_others_can_change(file).is_none()
                && self.stays_among_the_programs(file)
        })
    }

    pub fn has(&self, name: &str) -> bool {
        let mut folders = FOLDERS.iter().map(|folder| self.root.join(folder));
        folders.any(|folder| folder.join(name).symlink_metadata().is_ok())
    }

    fn stays_among_the_programs(&self, file: &Path) -> bool {
        let mut places = PLACES_OF_PROGRAMS.iter().map(|place| self.root.join(place));
        resolve_path(file).is_ok_and(|real| places.any(|place| real.starts_with(place)))
    }

    pub fn find_what_others_can_change(&self, file: &Path) -> Option<PathBuf> {
        use std::cell::RefCell;
        use std::fs;
        use std::io;

        use super::entries::is_only_in_the_hands_of;
        use crate::safety::walk_through_links;

        let last_entered = RefCell::new(file.to_path_buf());
        let check = |entered: &Path| {
            last_entered.replace(entered.to_path_buf());
            let found = fs::symlink_metadata(entered)?;
            let is_link = found.is_symlink();
            let is_safe = entered.starts_with(&self.root)
                && is_only_in_the_hands_of(self.administrator, entered, &found)?;
            let is_above_the_root = entered != self.root && self.root.starts_with(entered);
            if is_safe || is_above_the_root {
                return is_link.then(|| fs::read_link(entered)).transpose();
            }
            Err(io::ErrorKind::PermissionDenied.into())
        };
        let checked = check(&self.root).and_then(|_| walk_through_links(file, &check));
        checked.err().map(|_| last_entered.into_inner())
    }
}

#[cfg(windows)]
impl SystemPrograms {
    pub fn of_this_computer() -> Self {
        Self {
            root: crate::platform::find_windows_folder().unwrap_or_default(),
        }
    }

    pub fn in_folder(root: &Path) -> Self {
        Self {
            root: resolve_path(root).unwrap_or_else(|_| root.to_path_buf()),
        }
    }

    pub fn write_search_path(&self) -> OsString {
        let folders = [self.root.join("System32"), self.root.clone()];
        env::join_paths(folders).unwrap_or_default()
    }

    #[allow(
        clippy::unused_self,
        reason = "the owner of a file is compared on the other systems"
    )]
    pub fn find_what_others_can_change(&self, _file: &Path) -> Option<PathBuf> {
        None
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let file = self.root.join("System32").join(format!("{name}.exe"));
        file.is_file().then_some(file)
    }
}
