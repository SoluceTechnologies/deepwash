use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::LeftAlone;
use crate::applications::{LocalPaths, NotLocal};
use crate::model::FileIdentity;
use crate::platform::{Kind, Meta, Mounts, metadata, normalize_for_comparison, resolve_path};
use crate::safety::{Reach, System};
use crate::scan::locking::lock;

const ANOTHER_DISK: &str = "another disk is mounted there";
const FOLDER_IS_A_LINK: &str = "it is a link, and what it leads to may belong to something else";
const NOT_ORDINARY: &str = "it is neither a file, a folder nor a link";
const NOT_PERMITTED: i32 = 1;
const NEEDS_PERMISSION: &str = "it needs permission: allow Full Disk Access for this terminal in System Settings, Privacy & Security";
const NOT_LISTED: &str = "its folder does not list it under this name";

type Listing = Arc<Vec<OsString>>;

pub(super) struct Entry {
    pub path: PathBuf,
    pub kind: Kind,
}

pub(super) struct Disk {
    pub local: LocalPaths,
    mounts: Mounts,
    listings: Mutex<HashMap<PathBuf, Listing>>,
}

impl Disk {
    pub fn new(mounts: Mounts, home: &Path, reach: Reach) -> Self {
        Self {
            local: LocalPaths::new(mounts.clone(), home, reach),
            mounts,
            listings: Mutex::default(),
        }
    }

    pub fn resolve(&self, path: &Path) -> Result<PathBuf, LeftAlone> {
        let real = self.local.resolve(path);
        real.map_err(|problem| explain(path, &problem))
    }

    pub fn enter(&self, start: &Path, names: &[String]) -> Result<Option<PathBuf>, LeftAlone> {
        let folder: PathBuf = [start.to_path_buf()]
            .into_iter()
            .chain(names.iter().map(PathBuf::from))
            .collect();
        match self.local.resolve(&folder) {
            Ok(real) if real == folder => {}
            Ok(_) => return Err(LeftAlone::new(&folder, FOLDER_IS_A_LINK)),
            Err(NotLocal::Missing) => return Ok(None),
            Err(problem) => return Err(explain(&folder, &problem)),
        }
        let mut below_the_start = folder.ancestors().take_while(|place| *place != start);
        match below_the_start.find(|place| self.mounts.is_mount_point(place)) {
            Some(mount) => Err(LeftAlone::new(mount, ANOTHER_DISK)),
            None => Ok(Some(folder)),
        }
    }

    pub fn find(&self, folder: &Path, name: &str) -> Result<Option<Entry>, LeftAlone> {
        let path = folder.join(name);
        if self.mounts.at_or_below(&path).is_some() {
            return Err(LeftAlone::new(&path, ANOTHER_DISK));
        }
        let Some(found) = look_at(&path)? else {
            return Ok(None);
        };
        if found.kind == Kind::Other {
            return Err(LeftAlone::new(&path, NOT_ORDINARY));
        }
        match find_listed_name(&self.list(folder)?, folder, name, found.identity) {
            Some(listed) => Ok(Some(Entry {
                path: folder.join(listed),
                kind: found.kind,
            })),
            None => Err(LeftAlone::new(&path, NOT_LISTED)),
        }
    }

    pub fn list(&self, folder: &Path) -> Result<Listing, LeftAlone> {
        if let Some(known) = lock(&self.listings).get(folder) {
            return Ok(Arc::clone(known));
        }
        let entries = self.local.list_folder(folder);
        let entries = entries.map_err(|problem| explain(folder, &problem))?;
        let names = entries.iter().filter_map(|entry| entry.file_name());
        let names: Listing = Arc::new(names.map(OsString::from).collect());
        lock(&self.listings).insert(folder.to_path_buf(), Arc::clone(&names));
        Ok(names)
    }

    pub fn find_file_below(
        &self,
        folder: &Path,
        says_nothing: impl Fn(&Path) -> bool,
    ) -> Result<Option<PathBuf>, LeftAlone> {
        let mut folders = vec![folder.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let entries = match self.local.list_folder(&folder) {
                Ok(entries) => entries,
                Err(NotLocal::Missing) => continue,
                Err(problem) => return Err(explain(&folder, &problem)),
            };
            for entry in entries {
                match look_at(&entry)?.map(|found| found.kind) {
                    None => {}
                    Some(_) if says_nothing(&entry) => {}
                    Some(Kind::Dir) => folders.push(entry),
                    Some(Kind::File | Kind::Symlink | Kind::Other) => return Ok(Some(entry)),
                }
            }
        }
        Ok(None)
    }

    pub fn list_spellings_of_a_place(&self, place: &Path) -> Vec<PathBuf> {
        let real = self.local.resolve(place).ok();
        let whole = real.as_deref().and_then(|real| resolve_path(real).ok());
        let spellings = [Some(place.to_path_buf()), real, whole];
        normalize_all(spellings)
    }

    pub fn list_spellings_of_an_entry(&self, entry: &Path) -> Vec<PathBuf> {
        let folder = entry.parent().and_then(|folder| resolve_path(folder).ok());
        let whole = folder.and_then(|folder| Some(folder.join(entry.file_name()?)));
        normalize_all([Some(entry.to_path_buf()), whole])
    }
}

fn normalize_all(paths: impl IntoIterator<Item = Option<PathBuf>>) -> Vec<PathBuf> {
    let paths = paths.into_iter().flatten();
    paths.map(|path| normalize_for_comparison(&path)).collect()
}

fn look_at(path: &Path) -> Result<Option<Meta>, LeftAlone> {
    match metadata(path).map_err(NotLocal::from) {
        Ok(found) => Ok(Some(found)),
        Err(NotLocal::Missing) => Ok(None),
        Err(problem) => Err(explain(path, &problem)),
    }
}

fn find_listed_name<'a>(
    listing: &'a [OsString],
    folder: &Path,
    name: &str,
    identity: FileIdentity,
) -> Option<&'a OsString> {
    let is_the_same = |listed: &&OsString| {
        let same: io::Result<bool> =
            metadata(&folder.join(listed)).map(|found| found.identity == identity);
        same.unwrap_or(false)
    };
    let in_another_case = |listed: &&OsString| {
        listed.to_string_lossy().to_lowercase() == name.to_lowercase() && is_the_same(listed)
    };
    let exact = listing.iter().find(|listed| *listed == name);
    exact.or_else(|| listing.iter().find(in_another_case))
}

pub(super) fn is_refused_by_the_privacy_settings(error: &io::Error, system: System) -> bool {
    system == System::MacOs && error.raw_os_error() == Some(NOT_PERMITTED)
}

fn explain(path: &Path, problem: &NotLocal) -> LeftAlone {
    let path = match problem {
        NotLocal::OnServer(mount) => mount,
        _ => path,
    };
    if let NotLocal::Unreadable(error) = problem
        && is_refused_by_the_privacy_settings(error, System::CURRENT)
    {
        return LeftAlone::new(path, NEEDS_PERMISSION);
    }
    LeftAlone::new(path, format!("it {problem}"))
}
