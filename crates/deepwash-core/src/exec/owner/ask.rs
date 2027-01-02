use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::answer::{Going, read_answer};
use super::command_line::fill_all;
use super::environment::clear_environment;
use super::folders::{OwnerFolders, find_real_place};
use super::row::{OwnerQuestion, OwnerRow, Reading};
use super::{NotOffered, OwnerTools};
use crate::exec::probe::{ProbeError, Program, start_question};
use crate::model::CancelToken;

const LONGEST_QUESTION: Duration = Duration::from_secs(60);
const SNAP_FILE: &str = "snap";

pub(super) struct Question<'a> {
    pub name: Program,
    pub file: &'a Path,
    pub arguments: Vec<String>,
    pub variables: &'a [(&'a str, &'a str)],
    pub code_of_an_answer: Option<i32>,
    pub search_path: OsString,
}

impl OwnerTools {
    pub(super) fn ask(
        &self,
        question: Question,
        cancel: &CancelToken,
    ) -> Result<Vec<u8>, ProbeError> {
        let limits = (LONGEST_QUESTION, question.code_of_an_answer);
        start_question(question.name, question.file, limits, cancel, |asked| {
            clear_environment(asked, &question.search_path);
            asked
                .envs(question.variables.iter().copied())
                .current_dir(self.root())
                .args(&question.arguments);
        })
    }

    pub(super) fn ask_about_its_folder(
        &self,
        row: &OwnerRow,
        question: &OwnerQuestion,
        program: &Path,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<Vec<Going>, NotOffered> {
        let pattern = row.empties.write();
        let place = folders.locate(pattern, self.root(), &[]);
        let place = place.ok_or(NotOffered::NothingToDo)?;
        let (place, name) = match question.reading {
            Reading::OldPackages => (read_place(&place)?, Program::Paccache),
            Reading::OldSnapRevisions if holds_no_snap(&place) => {
                return Err(NotOffered::NothingToDo);
            }
            Reading::OldSnapRevisions => (Some(PathBuf::new()), Program::Snap),
            Reading::Removal(_) => return Err(NotOffered::NothingToDo),
        };
        let place = write_as_text(&place.ok_or(NotOffered::NothingToDo)?)?;
        let asked = Question {
            name,
            file: program,
            arguments: fill_all(question.arguments, &place, &[]),
            variables: question.variables,
            code_of_an_answer: question.code_of_an_answer,
            search_path: self.choose_search_path(row),
        };
        let answer = self.ask(asked, cancel);
        let answer = answer.map_err(|error| NotOffered::Unknown(error.to_string()))?;
        read_answer(question.reading, &answer, "")
            .map_err(|problem| NotOffered::Unknown(format!("{name}: {problem}")))
    }
}

fn holds_no_snap(pattern_of_a_snap: &Path) -> bool {
    let Some(folder) = pattern_of_a_snap.parent() else {
        return true;
    };
    match fs::read_dir(folder) {
        Ok(entries) => !entries.into_iter().any(|entry| {
            entry.is_ok_and(|entry| {
                let path = entry.path();
                path.extension().is_some_and(|end| end == SNAP_FILE)
            })
        }),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

pub(super) fn read_place(place: &Path) -> Result<Option<PathBuf>, NotOffered> {
    find_real_place(place).map_err(|error| {
        NotOffered::Unknown(format!("'{}' cannot be read: {error}", place.display()))
    })
}

pub(super) fn write_as_text(path: &Path) -> Result<String, NotOffered> {
    path.to_str().map(str::to_string).ok_or_else(|| {
        NotOffered::Unknown(format!(
            "'{}' is not valid text, so no command can name it",
            path.display()
        ))
    })
}
