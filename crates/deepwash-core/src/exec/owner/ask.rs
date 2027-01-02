use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::answer::{Answer, read_answer};
use super::command_line::fill_all;
use super::folders::{OwnerFolders, find_real_place};
use super::row::{OwnerQuestion, OwnerRow, Reading};
use super::{NotOffered, OwnerTools};
use crate::exec::probe::{Program, start_question};
use crate::model::CancelToken;

const LONGEST_QUESTION: Duration = Duration::from_secs(60);
const SNAP_FILE: &str = "snap";

impl OwnerTools {
    pub(super) fn ask(
        &self,
        row: &OwnerRow,
        question: &OwnerQuestion,
        program: &Path,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<Answer, NotOffered> {
        let pattern = row.empties.write();
        let place = folders.locate(pattern, self.root(), &[]);
        let place = place.ok_or_else(not_located)?;
        let (place, name) = match question.reading {
            Reading::OldPackages => (read_place(&place)?, Program::Paccache),
            Reading::OldSnapRevisions if holds_no_snap(&place)? => return Ok(Answer::default()),
            Reading::OldSnapRevisions => (PathBuf::new(), Program::Snap),
            Reading::EntriesOfTheAdministrator => return Ok(Answer::default()),
        };
        let place = write_as_text(&place)?;
        let arguments = fill_all(question.arguments, &place, &[]);
        let environment = self.choose_environment(row);
        let environment = environment.map_err(|error| NotOffered::Unknown(error.to_string()))?;
        let answer = start_question(name, program, LONGEST_QUESTION, cancel, |asked| {
            environment.replace_that_of(asked);
            asked.current_dir(self.root()).args(&arguments);
        });
        let answer = answer.map_err(|error| NotOffered::Unknown(error.to_string()))?;
        read_answer(question.reading, &answer)
            .map_err(|problem| NotOffered::Unknown(format!("{name}: {problem}")))
    }
}

fn holds_no_snap(pattern_of_a_snap: &Path) -> Result<bool, NotOffered> {
    let folder = pattern_of_a_snap.parent().ok_or_else(not_located)?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(NotOffered::NoPlace(folder.to_path_buf()));
        }
        Err(_) => return Ok(false),
    };
    let mut may_be_snaps = entries.into_iter().map(|entry| {
        entry.map_or(true, |entry| {
            let path = entry.path();
            path.extension().is_some_and(|end| end == SNAP_FILE)
        })
    });
    Ok(!may_be_snaps.any(|may_be_one| may_be_one))
}

pub(super) fn read_place(place: &Path) -> Result<PathBuf, NotOffered> {
    let found = find_real_place(place).map_err(|error| {
        NotOffered::Unknown(format!("'{}' cannot be read: {error}", place.display()))
    })?;
    found.ok_or_else(|| NotOffered::NoPlace(place.to_path_buf()))
}

pub(super) fn not_located() -> NotOffered {
    NotOffered::Unknown("its folder could not be located".into())
}

pub(super) fn write_as_text(path: &Path) -> Result<String, NotOffered> {
    path.to_str().map(str::to_string).ok_or_else(|| {
        NotOffered::Unknown(format!(
            "'{}' is not valid text, so no command can name it",
            path.display()
        ))
    })
}
