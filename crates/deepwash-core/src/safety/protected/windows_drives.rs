use std::path::{Path, PathBuf};

use super::ProtectedPaths;
use crate::safety::Refusal;
use crate::safety::system::System;

const FOLDER_OF_MOUNTS: &str = "mnt";
const DRIVE: &str = "C:";
const SHORT_NAME_MARK: char = '~';

#[derive(Debug)]
pub(super) struct WindowsDrives {
    protection: Box<ProtectedPaths>,
}

impl WindowsDrives {
    pub fn plan() -> Self {
        Self {
            protection: Box::new(ProtectedPaths::plan_for_anyone(System::Windows)),
        }
    }

    pub fn list_names_for(&self, path: &Path) -> Option<&[&'static str]> {
        MountedPath::read(path).map(|_| self.protection.names.as_slice())
    }

    pub fn check_path(&self, path: &Path) -> Result<(), Refusal> {
        let Some(mounted) = MountedPath::read(path) else {
            return Ok(());
        };
        if mounted.names.iter().any(|name| is_short_name(name)) {
            return Err(Refusal::AmbiguousName {
                path: path.to_path_buf(),
                problem: "has the form of a short name",
            });
        }
        let windows_path = mounted.translate();
        self.protection
            .check_spelling(&windows_path, &windows_path)
            .map_err(|refusal| mounted.explain(path, refusal))
    }
}

struct MountedPath {
    drive: String,
    names: Vec<String>,
}

impl MountedPath {
    fn read(path: &Path) -> Option<Self> {
        let mut names = System::Linux.split_names(path).into_iter();
        names.next().filter(|name| name == FOLDER_OF_MOUNTS)?;
        let letter = names.next().filter(|name| is_drive_letter(name))?;
        Some(Self {
            drive: format!("/{FOLDER_OF_MOUNTS}/{letter}"),
            names: names.collect(),
        })
    }

    fn translate(&self) -> PathBuf {
        System::Windows.write_path(&format!("{DRIVE}/{}", self.names.join("/")))
    }

    fn explain(&self, path: &Path, refusal: Refusal) -> Refusal {
        let Refusal::Protected {
            folder, overlap, ..
        } = refusal
        else {
            return refusal;
        };
        Refusal::Protected {
            path: path.to_path_buf(),
            folder: self.restore(&folder),
            overlap,
        }
    }

    fn restore(&self, folder: &Path) -> PathBuf {
        let folder = folder.to_string_lossy().replace('\\', "/");
        match folder.strip_prefix(DRIVE) {
            Some(rest) => format!("{}{}", self.drive, rest.trim_end_matches('/')).into(),
            None => folder.into(),
        }
    }
}

fn is_drive_letter(name: &str) -> bool {
    name.len() == 1 && name.starts_with(|letter: char| letter.is_ascii_alphabetic())
}

fn is_short_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    stem.rsplit_once(SHORT_NAME_MARK)
        .is_some_and(|(start, number)| {
            !start.is_empty()
                && !number.is_empty()
                && number.chars().all(|digit| digit.is_ascii_digit())
        })
}
