use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::search::is_old_enough;
use crate::exec::owner::OwnerTools;
use crate::exec::owner::system_program::SystemPrograms;
use crate::model::FileIdentity;
#[cfg(target_os = "macos")]
use crate::platform::{gives_rights_beyond_its_mode, is_held_by_the_system};
use crate::platform::{metadata, resolve_path};

const WRITABLE_BY_OTHERS: u32 = 0o022;
const ONLY_THE_OWNER_REPLACES_AN_ENTRY: u32 = 0o1000;

pub(in crate::exec::owner) fn is_only_in_the_hands_of(
    administrator: u32,
    path: &Path,
    found: &Metadata,
) -> io::Result<bool> {
    let is_closed = found.is_symlink() || found.mode() & WRITABLE_BY_OTHERS == 0;
    Ok(found.uid() == administrator && is_closed && !gives_rights_beyond_its_mode(path)?)
}

pub(super) fn identify_what_only_the_administrator_holds(
    path: &Path,
    programs: &SystemPrograms,
) -> Option<FileIdentity> {
    let entry = fs::symlink_metadata(path).ok()?;
    let place = fs::symlink_metadata(path.parent()?).ok()?;
    if entry.is_symlink() || entry.dev() != place.dev() {
        return None;
    }
    let identity = metadata(path).ok()?.identity;
    let mut newest = UNIX_EPOCH;
    let mut waiting = vec![path.to_path_buf()];
    while let Some(path) = waiting.pop() {
        let found = fs::symlink_metadata(&path).ok()?;
        let has_one_name = found.nlink() == 1;
        let is_ordinary = found.is_file() && has_one_name || found.is_dir() || found.is_symlink();
        let is_only_of_the_administrator =
            is_only_in_the_hands_of(programs.administrator, &path, &found).ok()?;
        if !is_ordinary
            || !is_only_of_the_administrator
            || found.dev() != entry.dev()
            || is_held_by_the_system(&found)
        {
            return None;
        }
        newest = newest.max(found.modified().ok()?);
        if found.is_dir() {
            for inside in fs::read_dir(&path).ok()? {
                waiting.push(inside.ok()?.path());
            }
        }
    }
    is_old_enough(newest).then_some(identity)
}

impl OwnerTools {
    pub(super) fn find_what_others_can_replace(&self, place: &Path) -> Option<PathBuf> {
        let programs = &self.system_programs;
        let on_the_way = programs.find_what_others_can_change(place.parent()?);
        on_the_way.or_else(|| {
            let is_safe = is_safe_to_share(place, programs.administrator).unwrap_or(false);
            (!is_safe).then(|| place.to_path_buf())
        })
    }
}

fn is_safe_to_share(place: &Path, administrator: u32) -> io::Result<bool> {
    let found = fs::symlink_metadata(place)?;
    let keeps_entries = found.mode() & ONLY_THE_OWNER_REPLACES_AN_ENTRY != 0
        || found.mode() & WRITABLE_BY_OTHERS == 0;
    Ok(found.is_dir()
        && found.uid() == administrator
        && keeps_entries
        && resolve_path(place)? == place
        && !gives_rights_beyond_its_mode(place)?)
}

#[cfg(target_os = "linux")]
#[allow(
    clippy::unnecessary_wraps,
    reason = "an access list shows in the mode on Linux, and is read on macOS"
)]
fn gives_rights_beyond_its_mode(_path: &Path) -> io::Result<bool> {
    Ok(false)
}

#[cfg(target_os = "linux")]
fn is_held_by_the_system(_found: &Metadata) -> bool {
    false
}
