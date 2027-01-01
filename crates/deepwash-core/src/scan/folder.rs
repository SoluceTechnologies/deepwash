use std::ffi::OsStr;
use std::path::PathBuf;

use crate::platform::Mounts;

pub struct Folder {
    pub path: PathBuf,
    has_mount_below: bool,
}

impl Folder {
    pub fn start(path: PathBuf, mounts: &Mounts) -> Self {
        Self {
            has_mount_below: mounts.has_mount_below(&path),
            path,
        }
    }

    pub fn has_mount_below(&self) -> bool {
        self.has_mount_below
    }

    pub fn is_mount_point(&self, name: &OsStr, mounts: &Mounts) -> bool {
        self.has_mount_below && mounts.is_mount_point(&self.path.join(name))
    }

    pub fn subfolder(&self, name: &OsStr, mounts: &Mounts) -> Self {
        let path = self.path.join(name);
        Self {
            has_mount_below: self.has_mount_below && mounts.has_mount_below(&path),
            path,
        }
    }
}
