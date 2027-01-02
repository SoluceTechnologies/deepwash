use std::io;
use std::path::{Path, PathBuf};

use super::command_line::fill;
use crate::platform::{metadata, resolve_path};

const START_IN_THE_HOME: &str = "~/";
const START_IN_LOCAL_DATA: &str = "%LOCALAPPDATA%/";
const START_IN_THE_SYSTEM: &str = "%SystemRoot%/";
const START_IN_THE_PREFIX: &str = "{prefix}/";

pub(crate) struct OwnerFolders<'a> {
    pub home: &'a Path,
    pub local_data: &'a Path,
}

pub(super) struct FoldersOfAProgram<'a> {
    pub folders: &'a OwnerFolders<'a>,
    pub root: &'a Path,
    pub program: &'a Path,
}

impl FoldersOfAProgram<'_> {
    pub fn locate(&self, pattern: &str, extra: &[String]) -> Option<PathBuf> {
        let starts = [
            (START_IN_THE_HOME, Some(self.folders.home)),
            (START_IN_LOCAL_DATA, Some(self.folders.local_data)),
            (START_IN_THE_SYSTEM, Some(self.root)),
            (START_IN_THE_PREFIX, self.find_prefix()),
            ("/", Some(self.root)),
        ];
        let mut starts = starts.into_iter();
        let (folder, below) =
            starts.find_map(|(start, folder)| Some((folder, pattern.strip_prefix(start)?)))?;
        let names = fill(below, "", extra);
        let names = names.split('/');
        Some(names.fold(folder?.to_path_buf(), |path, name| path.join(name)))
    }

    fn find_prefix(&self) -> Option<&Path> {
        self.program.parent()?.parent()
    }
}

pub(super) fn find_real_place(place: &Path) -> io::Result<Option<PathBuf>> {
    let found = resolve_path(place).and_then(|real| metadata(&real).map(|_| real));
    match found {
        Ok(real) => Ok(Some(real)),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
