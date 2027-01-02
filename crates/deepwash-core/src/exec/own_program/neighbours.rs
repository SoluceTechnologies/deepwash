use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};

use super::records::PACKAGE;
use crate::exec::{OwnerTools, Staying};
use crate::platform::resolve_path;

const FILES_OF_THE_REPOSITORY: [&str; 2] = [
    "etc/apt/sources.list.d/deepwash.list",
    "usr/share/keyrings/deepwash.gpg",
];

pub(super) fn list_other_programs(tools: &OwnerTools, own: Option<&Path>) -> Vec<PathBuf> {
    let found = tools.list_in_search_path(&format!("{PACKAGE}{EXE_SUFFIX}"));
    let mut others = Vec::new();
    for file in found {
        let real = resolve_path(&file).unwrap_or(file);
        if Some(real.as_path()) != own && !others.contains(&real) {
            others.push(real);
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
