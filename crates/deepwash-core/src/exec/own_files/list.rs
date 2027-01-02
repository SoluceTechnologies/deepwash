use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{locate_config_file, locate_lock_of_the_settings};
use crate::exec::touch_id::locate_private_copy;
use crate::journal::list_journal_files;
use crate::model::FileIdentity;
use crate::platform::{Dirs, Kind, metadata};
use crate::run_lock::locate_lock;
use crate::scan::locate_totals;

const END_OF_A_TEMPORARY_FILE: &str = ".tmp";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OwnFileKind {
    Settings,
    LastTotals,
    Working,
    History,
    Lock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnFile {
    path: PathBuf,
    folder: PathBuf,
    kind: OwnFileKind,
    identity: FileIdentity,
}

impl OwnFile {
    #[cfg(all(test, unix))]
    pub(crate) fn pretend(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            folder: path.parent().unwrap().to_path_buf(),
            kind: OwnFileKind::Working,
            identity: metadata(path).unwrap().identity,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kind(&self) -> OwnFileKind {
        self.kind
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn identity(&self) -> FileIdentity {
        self.identity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staying {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Debug, Default)]
pub(in crate::exec) struct OwnFiles {
    pub files: Vec<OwnFile>,
    pub staying: Vec<Staying>,
}

pub(in crate::exec) fn list_own_files(dirs: &Dirs) -> OwnFiles {
    let known = list_known_files(dirs);
    let mut found = OwnFiles::default();
    let mut folders = vec![&dirs.config, &dirs.cache, &dirs.state];
    folders.sort();
    folders.dedup();
    for folder in folders {
        if let Err(reason) = found.add_folder(folder, &known) {
            found.stay(folder, reason);
        }
    }
    found.files.sort_by(|one, other| {
        let order = |file: &OwnFile| (file.kind, file.path.clone());
        order(one).cmp(&order(other))
    });
    found
}

impl OwnFiles {
    fn add_folder(
        &mut self,
        folder: &Path,
        known: &[(PathBuf, OwnFileKind)],
    ) -> Result<(), String> {
        let explain = |error: io::Error| format!("it cannot be read: {error}");
        match metadata(folder) {
            Ok(found) if found.kind == Kind::Dir => {}
            Ok(_) => return Err("it is not a folder but a link or a file of yours".into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(explain(error)),
        }
        for entry in fs::read_dir(folder).map_err(explain)? {
            let path = entry.map_err(explain)?.path();
            let kind = find_kind(&path, known);
            match (kind, metadata(&path)) {
                (Some(kind), Ok(found)) if matches!(found.kind, Kind::File | Kind::Symlink) => {
                    self.files.push(OwnFile {
                        folder: folder.to_path_buf(),
                        kind,
                        identity: found.identity,
                        path,
                    });
                }
                _ => self.stay(&path, "Deepwash did not write it".into()),
            }
        }
        Ok(())
    }

    pub fn stay(&mut self, path: &Path, reason: String) {
        self.staying.push(Staying {
            path: path.to_path_buf(),
            reason,
        });
    }
}

fn list_known_files(dirs: &Dirs) -> Vec<(PathBuf, OwnFileKind)> {
    let journal = list_journal_files(dirs).into_iter();
    let others = [
        (locate_config_file(dirs), OwnFileKind::Settings),
        (locate_totals(dirs), OwnFileKind::LastTotals),
        (locate_lock_of_the_settings(dirs), OwnFileKind::Working),
        (locate_private_copy(dirs), OwnFileKind::Working),
        (locate_lock(dirs), OwnFileKind::Lock),
    ];
    journal
        .map(|file| (file, OwnFileKind::History))
        .chain(others)
        .collect()
}

fn find_kind(path: &Path, known: &[(PathBuf, OwnFileKind)]) -> Option<OwnFileKind> {
    let mut known = known.iter();
    let (_, kind) = known.find(|(file, _)| {
        file.parent() == path.parent() && is_same_or_temporary(path.file_name(), file.file_name())
    })?;
    Some(*kind)
}

fn is_same_or_temporary(name: Option<&OsStr>, known: Option<&OsStr>) -> bool {
    let (Some(name), Some(known)) = (name.and_then(OsStr::to_str), known.and_then(OsStr::to_str))
    else {
        return false;
    };
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let numbers = name
        .strip_prefix(known)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_suffix(END_OF_A_TEMPORARY_FILE))
        .and_then(|rest| rest.split_once('.'));
    name == known
        || numbers.is_some_and(|(process, sequence)| is_number(process) && is_number(sequence))
}
