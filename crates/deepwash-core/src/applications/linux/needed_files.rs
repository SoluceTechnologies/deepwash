use std::path::{Path, PathBuf};

use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::safety::{NEEDED_FILES, REASON_OF_COMPULSORY_PARTS};

const DESCRIPTIONS: [&str; 2] = ["usr/share/metainfo", "usr/share/appdata"];
const LARGEST_DESCRIPTION: u64 = 2_000_000;
const MARK_OF_A_COMPULSORY_PART: &[u8] = b"<compulsory_for_desktop>";
const KERNEL_NAME: &str = "proc/sys/kernel/osrelease";
const LONGEST_KERNEL_NAME: u64 = 200;
const EVERY_FILE: &str = "*";

pub(super) type NeededFile = (PathBuf, &'static str);

pub(super) fn list_needed_files(machine: &Machine) -> Result<Vec<NeededFile>, String> {
    let mut files = list_files_of_the_table(machine)?;
    for folder in DESCRIPTIONS.map(|folder| machine.root.join(folder)) {
        for file in list_folder(machine, &folder)? {
            let content = machine.local.read_start(&file, LARGEST_DESCRIPTION);
            let content = skip_what_is_not_here(content, &file)?.unwrap_or_default();
            let mut parts = content.windows(MARK_OF_A_COMPULSORY_PART.len());
            if parts.any(|part| part == MARK_OF_A_COMPULSORY_PART) {
                files.push((file, REASON_OF_COMPULSORY_PARTS));
            }
        }
    }
    Ok(add_real_files(machine, files))
}

fn list_files_of_the_table(machine: &Machine) -> Result<Vec<NeededFile>, String> {
    let kernel = read_kernel_name(machine);
    let mut files = Vec::new();
    for (row, reason) in NEEDED_FILES {
        let place = match *row {
            "{shell}" => machine.shell.map(Path::to_path_buf),
            "{deepwash}" => machine.own_program.map(Path::to_path_buf),
            row if row.contains("{kernel}") => {
                let kernel = kernel.as_deref().map_err(Clone::clone)?;
                Some(locate(machine, &row.replace("{kernel}", kernel)))
            }
            row => Some(locate(machine, row)),
        };
        let Some(place) = place else {
            continue;
        };
        if place.ends_with(EVERY_FILE) {
            let folder = place.parent().unwrap_or(&place);
            let inside = list_folder(machine, folder)?.into_iter();
            files.extend(inside.map(|file| (file, *reason)));
        } else {
            files.push((place, *reason));
        }
    }
    Ok(files)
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

fn add_real_files(machine: &Machine, files: Vec<NeededFile>) -> Vec<NeededFile> {
    let add_real_file = |(file, reason): NeededFile| {
        let real = machine.local.resolve(&file).ok();
        let real = real.filter(|real| *real != file).map(|real| (real, reason));
        std::iter::once((file, reason)).chain(real)
    };
    files.into_iter().flat_map(add_real_file).collect()
}

fn list_folder(machine: &Machine, folder: &Path) -> Result<Vec<PathBuf>, String> {
    let files = machine.local.list_folder(folder);
    Ok(skip_what_is_not_here(files, folder)?.unwrap_or_default())
}

fn skip_what_is_not_here<Found>(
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
