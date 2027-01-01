use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::compulsory_parts::list_compulsory_parts;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::safety::{NEEDED_FILES, Owner};

const KERNEL_NAME: &str = "proc/sys/kernel/osrelease";
const LONGEST_KERNEL_NAME: u64 = 200;
const KERNEL: &str = "{kernel}";
const SHELL: &str = "{shell}";
const DEEPWASH: &str = "{deepwash}";
const EVERY_FILE: &str = "*";

#[derive(Debug)]
pub(super) struct Needed {
    pub places: BTreeSet<PathBuf>,
    pub reason: &'static str,
    pub must_have_an_owner: bool,
}

pub(super) fn list_needed_files(machine: &Machine) -> Result<Vec<Needed>, String> {
    let kernel = read_kernel_name(machine)?;
    let mut needed = Vec::new();
    for row in NEEDED_FILES {
        let mut places = Vec::new();
        for place in row.places {
            places.extend(find_places(machine, place, &kernel)?);
        }
        let is_present = || {
            let mut places = places.iter();
            places.any(|place| machine.local.resolve(place).is_ok())
        };
        needed.push(Needed {
            must_have_an_owner: match row.owner {
                Owner::MayBeNobody => false,
                Owner::MustBeKnownWhenPresent => is_present(),
                Owner::MustBeKnown => true,
            },
            places: add_real_places(machine, places),
            reason: row.reason,
        });
    }
    for (part, reason) in list_compulsory_parts(machine)? {
        needed.push(Needed {
            places: add_real_places(machine, vec![part]),
            reason,
            must_have_an_owner: false,
        });
    }
    Ok(needed)
}

fn find_places(machine: &Machine, place: &str, kernel: &str) -> Result<Vec<PathBuf>, String> {
    if place == DEEPWASH {
        return Ok(machine
            .own_program
            .map(Path::to_path_buf)
            .into_iter()
            .collect());
    }
    if place.contains(SHELL) {
        let shell = machine.shell.and_then(Path::to_str);
        let name = shell.and_then(|shell| shell.rsplit('/').next());
        let text = if place == SHELL { shell } else { name };
        let place = text.map(|text| locate(machine, &place.replace(SHELL, text)));
        return Ok(place.into_iter().collect());
    }
    let place = locate(machine, &place.replace(KERNEL, kernel));
    match place.parent().filter(|_| place.ends_with(EVERY_FILE)) {
        Some(folder) => list_folder(machine, folder),
        None => Ok(vec![place]),
    }
}

fn locate(machine: &Machine, place: &str) -> PathBuf {
    machine.root.join(place.trim_start_matches('/'))
}

fn read_kernel_name(machine: &Machine) -> Result<String, String> {
    let file = machine.root.join(KERNEL_NAME);
    let name = machine.local.read_start(&file, LONGEST_KERNEL_NAME);
    let name = name.ok().and_then(|name| String::from_utf8(name).ok());
    let name = name.map(|name| name.trim().to_string());
    name.filter(|name| !name.is_empty() && !name.contains('/'))
        .ok_or_else(|| "The name of the kernel that runs cannot be read".into())
}

fn add_real_places(machine: &Machine, places: Vec<PathBuf>) -> BTreeSet<PathBuf> {
    let real_places = places
        .iter()
        .filter_map(|place| machine.local.resolve(place).ok());
    let real_places: Vec<PathBuf> = real_places.collect();
    places.into_iter().chain(real_places).collect()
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
