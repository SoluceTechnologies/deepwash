use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::ProtectedPaths;
use crate::platform::Dirs;
use crate::safety::system::System;
use crate::safety::{Overlap, Refusal};

const MOUNT_FOLDER: &str = "/mnt";
const DRIVE: &str = "C:";
const FOLDER_OF_PROFILES: &str = "users";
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
    drive: PathBuf,
    profile: Option<String>,
    names: Vec<String>,
}

impl MountedPath {
    fn read(path: &Path) -> Option<Self> {
        let below_mounts = path.strip_prefix(MOUNT_FOLDER).ok()?;
        let mut names = below_mounts
            .iter()
            .map(|name| name.to_string_lossy().into_owned());
        let letter = names.next().filter(|name| is_drive_letter(name))?;
        let names: Vec<_> = names.collect();
        let is_in_profiles = names
            .first()
            .is_some_and(|name| name.to_lowercase() == FOLDER_OF_PROFILES);
        Some(Self {
            drive: Path::new(MOUNT_FOLDER).join(letter),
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
        let is_folder_of_profiles = self.profile.is_none() && folder.starts_with(ANY_PROFILE);
        let (folder, overlap) = if is_folder_of_profiles {
            (path.to_path_buf(), Overlap::Same)
        } else {
            (self.restore(&folder), overlap)
        };
        Refusal::Protected {
            path: path.to_path_buf(),
            folder,
            overlap,
        }
    }

    fn restore(&self, folder: &Path) -> PathBuf {
        let names: Vec<_> = folder.iter().collect();
        let shown_drive = [self.drive.as_os_str()];
        match (&self.profile, names.as_slice()) {
            (Some(profile), [_, users, _, rest @ ..]) if folder.starts_with(ANY_PROFILE) => {
                let shown_profile = [*users, OsStr::new(profile)];
                shown_drive
                    .iter()
                    .chain(&shown_profile)
                    .chain(rest)
                    .collect()
            }
            (_, [first, rest @ ..]) if *first == DRIVE => shown_drive.iter().chain(rest).collect(),
            _ => folder.to_path_buf(),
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
