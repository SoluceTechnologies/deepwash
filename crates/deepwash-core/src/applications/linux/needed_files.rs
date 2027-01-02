use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::compulsory_parts::list_compulsory_parts;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::safety::{Lock, NEEDED_FILES, NeededFile};

const KERNEL_NAME: &str = "proc/sys/kernel/osrelease";
const LONGEST_KERNEL_NAME: u64 = 200;
const KERNEL: &str = "{kernel}";
const SHELL: &str = "{shell}";
const DEEPWASH: &str = "{deepwash}";
const EVERY_FILE: &str = "*";
const NO_SHELL: &str = "The shell of this account or of the administrator cannot be read, so nobody can tell which package holds it, and every package is locked";
const MERGED_FOLDERS: [&str; 4] = ["bin", "lib", "lib64", "sbin"];
const FOLDER_OF_MERGED_FOLDERS: &str = "usr";

#[derive(Debug)]
pub(super) struct Needed {
    pub places: BTreeSet<PathBuf>,
    pub reason: &'static str,
    pub without_owner: Otherwise,
}

#[derive(Debug)]
pub(super) enum Otherwise {
    Nothing,
    Everything,
    OwnersOf(BTreeSet<PathBuf>, &'static str),
    PackagesNamed(BTreeSet<String>, &'static str),
}

impl Needed {
    pub fn list_places_to_ask(&self) -> impl Iterator<Item = &Path> {
        let others = match &self.without_owner {
            Otherwise::OwnersOf(places, _) => Some(places),
            _ => None,
        };
        let others = others.into_iter().flatten();
        self.places.iter().chain(others).map(PathBuf::as_path)
    }
}

pub(super) fn list_needed_files(machine: &Machine) -> Result<Vec<Needed>, String> {
    let kernel = read_kernel_name(machine)?;
    let mut needed = Vec::new();
    for row in NEEDED_FILES {
        if row.places.contains(&SHELL) {
            needed.extend(list_shells(machine, row)?);
            continue;
        }
        needed.push(Needed {
            places: find_places(machine, row.places, &kernel)?,
            reason: row.reason,
            without_owner: match row.without_owner {
                Lock::Nothing | Lock::PackagesOfItsNames(_) => Otherwise::Nothing,
                Lock::Everything => Otherwise::Everything,
                Lock::OwnersOf(places, reason) => {
                    let readable = places
                        .iter()
                        .filter_map(|place| find_places(machine, &[place], &kernel).ok());
                    Otherwise::OwnersOf(readable.flatten().collect(), reason)
                }
            },
        });
    }
    for (part, reason) in list_compulsory_parts(machine)? {
        needed.push(Needed {
            places: add_spellings(machine, vec![part]),
            reason,
            without_owner: Otherwise::Nothing,
        });
    }
    Ok(needed)
}

fn list_shells(machine: &Machine, row: &NeededFile) -> Result<Vec<Needed>, String> {
    let shells = machine.shells.as_ref().ok_or(NO_SHELL)?;
    let describe = |shell: &PathBuf| {
        let shell = machine.root.join(shell.strip_prefix("/").unwrap_or(shell));
        let places = add_spellings(machine, vec![shell]);
        let names = places
            .iter()
            .filter_map(|place| place.file_name()?.to_str());
        let names = names.map(str::to_string).collect();
        Needed {
            places,
            reason: row.reason,
            without_owner: match row.without_owner {
                Lock::PackagesOfItsNames(reason) => Otherwise::PackagesNamed(names, reason),
                _ => Otherwise::Everything,
            },
        }
    };
    Ok(shells.iter().map(describe).collect())
}

fn find_places(
    machine: &Machine,
    rows: &[&str],
    kernel: &str,
) -> Result<BTreeSet<PathBuf>, String> {
    let mut places = Vec::new();
    for row in rows {
        if *row == DEEPWASH {
            places.extend(machine.own_program.map(Path::to_path_buf));
            continue;
        }
        let row = row.replace(KERNEL, kernel);
        let place = machine.root.join(row.trim_start_matches('/'));
        match place.parent().filter(|_| place.ends_with(EVERY_FILE)) {
            Some(folder) => places.extend(list_folder(machine, folder)?),
            None => places.push(place),
        }
    }
    Ok(add_spellings(machine, places))
}

fn add_spellings(machine: &Machine, places: Vec<PathBuf>) -> BTreeSet<PathBuf> {
    let real_places = places
        .iter()
        .filter_map(|place| machine.local.resolve(place).ok());
    let mut all: BTreeSet<PathBuf> = real_places.collect();
    all.extend(places);
    let others = all.iter().filter_map(|place| respell(machine.root, place));
    let others: Vec<PathBuf> = others.collect();
    all.extend(others);
    all
}

fn respell(root: &Path, place: &Path) -> Option<PathBuf> {
    let below_root = place.strip_prefix(root).ok()?;
    let is_merged = |path: &Path| MERGED_FOLDERS.iter().any(|folder| path.starts_with(folder));
    if is_merged(below_root) {
        return Some(root.join(FOLDER_OF_MERGED_FOLDERS).join(below_root));
    }
    let below_usr = below_root.strip_prefix(FOLDER_OF_MERGED_FOLDERS).ok()?;
    is_merged(below_usr).then(|| root.join(below_usr))
}

fn read_kernel_name(machine: &Machine) -> Result<String, String> {
    let file = machine.root.join(KERNEL_NAME);
    let name = machine.local.read_start(&file, LONGEST_KERNEL_NAME);
    let name = name.ok().and_then(|name| String::from_utf8(name).ok());
    let name = name.map(|name| name.trim().to_string());
    name.filter(|name| !name.is_empty() && !name.contains('/'))
        .ok_or_else(|| "The name of the kernel that runs cannot be read".into())
}

pub(super) fn list_folder(machine: &Machine, folder: &Path) -> Result<Vec<PathBuf>, String> {
    let files = machine.local.list_folder(folder);
    Ok(skip_what_is_not_here(files, folder)?.unwrap_or_default())
}

pub(super) fn skip_what_is_not_here<Found>(
    found: Result<Found, NotLocal>,
    path: &Path,
) -> Result<Option<Found>, String> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(problem) => problem.explain(path).map_or(Ok(None), |why| {
            Err(format!("{why}. So nobody can tell what the system needs"))
        }),
    }
}
