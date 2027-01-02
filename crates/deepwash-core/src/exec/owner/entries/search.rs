use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::names::{is_plain_name, write_fingerprint};
use super::system::identify_what_only_the_administrator_holds;
use crate::exec::owner::OwnerTools;
use crate::exec::owner::folders::locate_in_the_system;
use crate::exec::owner::row::OwnerRow;
use crate::model::FileIdentity;
use crate::platform::{Mounts, normalize_for_comparison, resolve_path};
use crate::units::has_reached_age;

pub(super) const FEWEST_DAYS: u32 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub name: String,
    pub identity: FileIdentity,
    pub fingerprint: String,
}

pub(super) struct Entries {
    pub found: Vec<Entry>,
    pub left_alone: usize,
}

pub(super) fn is_old_enough(newest: SystemTime) -> bool {
    has_reached_age(newest, SystemTime::now(), FEWEST_DAYS)
}

impl OwnerTools {
    pub(super) fn locate_entries(&self, row: &OwnerRow) -> Option<PathBuf> {
        let pattern = locate_in_the_system(row.empties.write(), self.root(), &[])?;
        pattern.parent().map(Path::to_path_buf)
    }

    pub(super) fn open_place(&self, place: &Path) -> Result<PathBuf, String> {
        let real = resolve_path(place)
            .map_err(|error| format!("'{}' cannot be read: {error}", place.display()))?;
        if normalize_for_comparison(&real) != normalize_for_comparison(place) {
            return Err(format!(
                "'{}' is behind a link, and Deepwash cleans it as the administrator only at its usual place",
                place.display()
            ));
        }
        match self.find_what_others_can_replace(&real) {
            Some(changeable) => Err(format!(
                "another account than the one of the administrator can replace '{}', so nothing in '{}' is removed as the administrator",
                changeable.display(),
                real.display()
            )),
            None => Ok(real),
        }
    }

    pub(super) fn find_entries(&self, place: &Path, only: Option<&str>) -> Result<Entries, String> {
        let mounts = Mounts::load()
            .map_err(|error| format!("the mounted disks could not be listed: {error}"))?;
        self.find_entries_beside(place, only, &mounts)
    }

    pub(super) fn find_entries_beside(
        &self,
        place: &Path,
        only: Option<&str>,
        mounts: &Mounts,
    ) -> Result<Entries, String> {
        let names = match only {
            Some(name) => vec![Some(name.to_string())],
            None => list_names(place)
                .map_err(|error| format!("'{}' cannot be listed: {error}", place.display()))?,
        };
        let count = names.len();
        let holds_no_mount = |name: &String| mounts.at_or_below(&place.join(name)).is_none();
        let found = names.into_iter().flatten().filter(holds_no_mount);
        let found = found.filter_map(|name| self.examine(place, name));
        let mut found: Vec<Entry> = found.collect();
        found.sort_by(|entry, next| entry.name.cmp(&next.name));
        Ok(Entries {
            left_alone: count - found.len(),
            found,
        })
    }

    pub(super) fn examine(&self, place: &Path, name: String) -> Option<Entry> {
        let path = place.join(Some(&name).filter(|name| is_plain_name(name))?);
        let identity = identify_what_only_the_administrator_holds(&path, &self.system_programs)?;
        Some(Entry {
            fingerprint: write_fingerprint(&name, &identity)?,
            name,
            identity,
        })
    }
}

fn list_names(place: &Path) -> io::Result<Vec<Option<String>>> {
    let entries = fs::read_dir(place)?;
    entries
        .map(|entry| Ok(entry?.file_name().into_string().ok()))
        .collect()
}
