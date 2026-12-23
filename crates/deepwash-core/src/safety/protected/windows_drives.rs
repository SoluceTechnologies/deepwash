use std::path::{Path, PathBuf};

use super::ProtectedPaths;
use crate::platform::Dirs;
use crate::safety::system::System;
use crate::safety::{Overlap, Refusal};

const FOLDER_OF_MOUNTS: &str = "mnt";
const DRIVE: &str = "C:";
const FOLDER_OF_PROFILES: &str = "Users";
const ANY_PROFILE: &str = "C:/Users/profile";
const SHORT_NAME_MARK: char = '~';

#[derive(Debug)]
pub(super) struct WindowsDrives {
    protection: Box<ProtectedPaths>,
}

impl WindowsDrives {
    pub fn plan_for(system: System) -> Option<Self> {
        let locate = |folder: &str| PathBuf::from(format!("{ANY_PROFILE}/{folder}/deepwash"));
        let dirs = Dirs {
            home: ANY_PROFILE.into(),
            config: locate("AppData/Roaming"),
            state: locate("AppData/Local"),
            cache: locate("AppData/Local"),
        };
        (system == System::Linux).then(|| Self {
            protection: Box::new(ProtectedPaths::plan(System::Windows, &dirs, None, &|_| {
                None
            })),
        })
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
        for windows_path in mounted.translate() {
            self.protection
                .check_spelling(&windows_path, &windows_path)
                .map_err(|refusal| mounted.explain(path, refusal))?;
        }
        Ok(())
    }
}

struct MountedPath {
    drive: String,
    profile: Option<String>,
    names: Vec<String>,
}

impl MountedPath {
    fn read(path: &Path) -> Option<Self> {
        let path = path.to_string_lossy();
        let mut names = path
            .split('/')
            .filter(|name| !name.is_empty() && *name != ".");
        names.next().filter(|name| *name == FOLDER_OF_MOUNTS)?;
        let letter = names.next().filter(|name| is_drive_letter(name))?;
        let names: Vec<_> = names.map(str::to_string).collect();
        let is_in_profiles = names
            .first()
            .is_some_and(|name| name.eq_ignore_ascii_case(FOLDER_OF_PROFILES));
        Some(Self {
            drive: format!("/{FOLDER_OF_MOUNTS}/{letter}"),
            profile: names.get(1).filter(|_| is_in_profiles).cloned(),
            names,
        })
    }

    fn translate(&self) -> impl Iterator<Item = PathBuf> {
        let in_profile = self.profile.as_ref().map(|_| (ANY_PROFILE, 2));
        let translate_below = |(start, translated_names): (&str, usize)| {
            format!("{start}/{}", self.names[translated_names..].join("/")).into()
        };
        in_profile
            .into_iter()
            .chain([(DRIVE, 0)])
            .map(translate_below)
    }

    fn explain(&self, path: &Path, refusal: Refusal) -> Refusal {
        let Refusal::Protected {
            folder, overlap, ..
        } = refusal
        else {
            return refusal;
        };
        let written_folder = folder.to_string_lossy().replace('\\', "/");
        let is_folder_of_profiles =
            self.profile.is_none() && written_folder.starts_with(ANY_PROFILE);
        let (folder, overlap) = if is_folder_of_profiles {
            (path.to_path_buf(), Overlap::Same)
        } else {
            (self.restore(&written_folder), overlap)
        };
        Refusal::Protected {
            path: path.to_path_buf(),
            folder,
            overlap,
        }
    }

    fn restore(&self, folder: &str) -> PathBuf {
        let drive = &self.drive;
        if let (Some(profile), Some(rest)) = (&self.profile, folder.strip_prefix(ANY_PROFILE)) {
            return format!("{drive}/{FOLDER_OF_PROFILES}/{profile}{rest}").into();
        }
        match folder.strip_prefix(DRIVE) {
            Some(rest) => format!("{drive}{rest}").into(),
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
