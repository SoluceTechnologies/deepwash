use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};

use super::records::PACKAGE;
use crate::exec::probe::is_executable;
use crate::exec::{OwnerTools, Staying};
use crate::platform::resolve_path;

const PLACES_OF_THE_SYSTEM: [&str; 4] = [
    "usr/bin",
    "usr/local/bin",
    "opt/homebrew/bin",
    "home/linuxbrew/.linuxbrew/bin",
];
const PLACES_IN_THE_HOME: [&str; 4] = [
    ".cargo/bin",
    ".local/bin",
    "AppData/Local/Microsoft/WinGet/Links",
    "AppData/Local/Microsoft/WindowsApps",
];
const FILES_OF_THE_REPOSITORY: [&str; 2] = [
    "etc/apt/sources.list.d/deepwash.list",
    "usr/share/keyrings/deepwash.gpg",
];

pub(super) fn list_other_programs(
    tools: &OwnerTools,
    home: &Path,
    own: Option<&Path>,
) -> Vec<PathBuf> {
    let name = format!("{PACKAGE}{EXE_SUFFIX}");
    let in_the_home = PLACES_IN_THE_HOME.iter();
    let in_the_home = in_the_home.map(|place| home.join(place).join(&name));
    let in_the_home = in_the_home.filter(|file| is_executable(file));
    let found = tools.list_everywhere(&name, &PLACES_OF_THE_SYSTEM);
    let mut known: Vec<PathBuf> = own.map(Path::to_path_buf).into_iter().collect();
    let mut others = Vec::new();
    for file in found.into_iter().chain(in_the_home) {
        let real = resolve_path(&file).unwrap_or_else(|_| file.clone());
        if !known.contains(&real) {
            known.push(real);
            others.push(file);
        }
    }
    others
}

pub(super) fn list_files_of_the_repository(tools: &OwnerTools) -> Vec<Staying> {
    let files = FILES_OF_THE_REPOSITORY.iter();
    let files = files.map(|file| tools.root().join(file));
    let files = files.filter(|file| file.symlink_metadata().is_ok());
    files
        .map(|path| Staying {
            reason: format!(
                "it belongs to the apt repository of Deepwash, for every account of this computer. To remove it, run: sudo rm {}",
                path.display()
            ),
            path,
        })
        .collect()
}
