use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::answer::Answer;
use crate::applications::{LocalPaths, RegistryView};
use crate::exec::{ProbeError, Question};
use crate::model::CancelToken;
use crate::platform::RegistryValue;

pub(super) type Ask<'a> = &'a (dyn Fn(&Question, &[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync);
pub(super) type FindVariable<'a> = &'a (dyn Fn(&str) -> Option<OsString> + Sync);
pub(super) type ListValues<'a> =
    &'a (dyn Fn(RegistryView, &str) -> io::Result<Option<Vec<RegistryValue>>> + Sync);

pub(super) struct Computer<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    pub local: LocalPaths,
    pub now: SystemTime,
    pub is_administrator: bool,
    pub cancel: &'a CancelToken,
    pub ask: Ask<'a>,
    pub find_variable: FindVariable<'a>,
    pub list_registry_values: ListValues<'a>,
}

impl Computer<'_> {
    pub fn ask(&self, question: &Question) -> Result<String, Answer> {
        match (self.ask)(question, &[]) {
            Ok(answer) => Ok(String::from_utf8_lossy(&answer).into_owned()),
            Err(ProbeError::NotInstalled { program }) => Err(Answer::does_not_apply(format!(
                "{program} was not found in the folders of PATH, so there is nothing to look at"
            ))),
            Err(error) => Err(Answer::unknown(error.to_string())),
        }
    }

    pub fn find_folder(&self, variable: &str, usual_place: &str) -> PathBuf {
        let moved = (self.find_variable)(variable).map(PathBuf::from);
        let moved = moved.filter(|folder| folder.is_absolute());
        moved.unwrap_or_else(|| self.home.join(usual_place))
    }

    pub fn list_folders(&self, variable: &str, usual_place: &str) -> Vec<PathBuf> {
        let listed = (self.find_variable)(variable).unwrap_or_default();
        let folders = std::env::split_paths(&listed).filter(|folder| folder.is_absolute());
        let folders: Vec<PathBuf> = folders.collect();
        if folders.is_empty() {
            vec![self.root.join(usual_place)]
        } else {
            folders
        }
    }

    pub fn is_started_with_systemd(&self) -> bool {
        let mark = self.root.join("run/systemd/system");
        self.local.is_folder(&mark).unwrap_or(false)
    }
}
