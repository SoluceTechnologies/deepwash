use std::collections::HashSet;
use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};

use super::records::PACKAGE;
use crate::exec::probe::is_executable;
use crate::exec::{OwnerTools, Staying, write_with_variables};
use crate::model::SUDO;
use crate::platform::{Kind, metadata, resolve_path};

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

#[derive(Default)]
pub(super) struct Neighbours {
    pub others: Vec<PathBuf>,
    pub links_to_the_program: Vec<Staying>,
}

pub(super) fn find_neighbours(tools: &OwnerTools, home: &Path, own: Option<&Path>) -> Neighbours {
    let name = format!("{PACKAGE}{EXE_SUFFIX}");
    let in_the_home = PLACES_IN_THE_HOME.iter();
    let in_the_home = in_the_home.map(|place| home.join(place).join(&name));
    let in_the_home = in_the_home.filter(|file| is_executable(file));
    let found = tools.list_everywhere(&name, &PLACES_OF_THE_SYSTEM);
    let (mut known, mut neighbours) = (HashSet::new(), Neighbours::default());
    for file in found.into_iter().chain(in_the_home) {
        let real = resolve_path(&file).unwrap_or_else(|_| file.clone());
        if Some(real.as_path()) != own {
            if known.insert(real) {
                neighbours.others.push(file);
            }
        } else if known.insert(file.clone())
            && let Some(link) = describe_link(file)
        {
            neighbours.links_to_the_program.push(link);
        }
    }
    neighbours
}

fn describe_link(file: PathBuf) -> Option<Staying> {
    let found = metadata(&file).ok();
    let link = found.filter(|found| found.kind == Kind::Symlink)?;
    let sudo = (link.owner_is_me != Some(true)).then(|| SUDO.to_string());
    let place = file.to_string_lossy().into_owned();
    let words: Vec<String> = sudo.into_iter().chain(["rm".into(), place]).collect();
    let command = write_with_variables(&words, &[]);
    Some(Staying {
        reason: format!(
            "it is a link to the program, which leads nowhere afterwards. To remove it, run: {command}"
        ),
        path: file,
    })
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
