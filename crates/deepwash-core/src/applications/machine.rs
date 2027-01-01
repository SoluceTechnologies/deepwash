use std::ffi::OsStr;
use std::path::Path;

use super::local_paths::LocalPaths;
use crate::exec::{ProbeError, Question};

pub(super) type Ask<'a> = &'a (dyn Fn(&Question, &[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync);

pub(super) struct Machine<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    pub own_program: Option<&'a Path>,
    pub shell: Option<&'a Path>,
    pub local: LocalPaths,
    pub ask: Ask<'a>,
}

impl Machine<'_> {
    pub fn ask_about_everything(&self, question: &Question) -> Result<Option<String>, String> {
        match (self.ask)(question, &[]) {
            Ok(answer) => Ok(Some(String::from_utf8_lossy(&answer).into_owned())),
            Err(ProbeError::NotInstalled { .. }) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }
}
