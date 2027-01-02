use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::listing::{Listing, Problem};
use super::surroundings::Surroundings;
use super::survey::Survey;
use crate::platform::{DirEntryMeta, Mounts};
use crate::providers::remote_way::find_remote_on_the_way;

impl Survey<'_> {
    pub(super) fn add_mount_point(&self, listing: &mut Listing, folder: &Path, name: OsString) {
        let place = folder.join(&name);
        if let Some(mount) = self.mounts().find_remote_around(&place, &self.home) {
            listing.remote_mounts.push(mount.to_path_buf());
            return;
        }
        let described = self.surroundings.disk.describe(&place);
        listing.add(described.map(|meta| DirEntryMeta { name, meta }));
    }

    pub(super) fn mounts(&self) -> &Mounts {
        self.surroundings.mounts
    }

    pub(super) fn check_is_near(&self, path: &Path) -> Result<(), Problem> {
        match find_remote_mount(self.surroundings, &self.home, path) {
            Some(mount) => Err(Problem::OnARemoteMount(mount)),
            None => Ok(()),
        }
    }

    pub(super) fn check_holder_is_near(&self, path: &Path) -> Result<(), Problem> {
        if let Some(mount) = self.mounts().find_remote_around(path, &self.home) {
            return Err(Problem::OnARemoteMount(mount.to_path_buf()));
        }
        self.check_is_near(path.parent().unwrap_or(path))
    }
}

pub fn find_remote_mount(surroundings: &Surroundings, home: &Path, path: &Path) -> Option<PathBuf> {
    find_remote_on_the_way(path, home, surroundings.mounts, surroundings.disk)
}
