use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::local_paths::LocalPaths;
use crate::exec::{ProbeError, Question};

pub(super) type Ask<'a> = &'a (dyn Fn(&Question, &[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync);
pub(super) type FindVariable<'a> = &'a (dyn Fn(&str) -> Option<OsString> + Sync);

pub(super) struct Machine<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    pub own_program: Option<&'a Path>,
    pub shell: Option<&'a Path>,
    pub local: LocalPaths,
    pub ask: Ask<'a>,
    pub find_variable: FindVariable<'a>,
}

impl Machine<'_> {
    pub fn ask_about_everything(&self, question: &Question) -> Result<Option<String>, String> {
        match (self.ask)(question, &[]) {
            Ok(answer) => Ok(Some(String::from_utf8_lossy(&answer).into_owned())),
            Err(ProbeError::NotInstalled { .. }) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn choose_folder(&self, variable: &str, usual: PathBuf) -> PathBuf {
        let chosen = (self.find_variable)(variable).map(PathBuf::from);
        chosen
            .filter(|folder| folder.is_absolute())
            .unwrap_or(usual)
    }
}
