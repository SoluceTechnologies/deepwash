use std::path::{Path, PathBuf};
use std::time::Duration;

use super::OwnerTools;
use super::answer::{Going, read_answer};
use super::command_line::{CommandLine, fill_all, write_for_a_person};
use super::environment::clear_environment;
use super::folders::{FoldersOfAProgram, OwnerFolders, find_real_place};
use super::row::{OwnerQuestion, OwnerRow, Reading};
use super::table::find_row;
use crate::exec::probe::{Program, start_question};
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::safety::System;

const LONGEST_QUESTION: Duration = Duration::from_secs(60);

pub(crate) struct OwnerOffer {
    pub row: &'static OwnerRow,
    pub target: Target,
    pub missing_rights: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NotOffered {
    NoProgram,
    NothingToDo,
    Unknown(String),
}

impl OwnerTools {
    pub(crate) fn has_program(&self, command: OwnerCommand, system: System) -> bool {
        find_row(command, system).is_some_and(|row| self.find_program(row).is_some())
    }

    pub(crate) fn offer(
        &self,
        command: OwnerCommand,
        system: System,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<Vec<OwnerOffer>, NotOffered> {
        let row = find_row(command, system).ok_or(NotOffered::NoProgram)?;
        let program = self.find_program(row).ok_or(NotOffered::NoProgram)?;
        let folders = FoldersOfAProgram {
            folders,
            root: self.root(),
            program: &program,
        };
        let going = match &row.question {
            Some(question) => self.ask(row, question, &folders, cancel)?,
            None => vec![Going {
                extra: Vec::new(),
                shown: String::new(),
            }],
        };
        let mut offers = Vec::new();
        for going in going {
            if let Some(target) = self.describe(row, &folders, going)? {
                let missing_rights = self.explain_missing_rights(row, &target);
                offers.push(OwnerOffer {
                    row,
                    target,
                    missing_rights,
                });
            }
        }
        if offers.is_empty() {
            return Err(NotOffered::NothingToDo);
        }
        Ok(offers)
    }

    fn ask(
        &self,
        row: &OwnerRow,
        question: &OwnerQuestion,
        folders: &FoldersOfAProgram,
        cancel: &CancelToken,
    ) -> Result<Vec<Going>, NotOffered> {
        let place = match folders.locate(row.empties.write(), &[]) {
            Some(place) if row.empties_a_folder() => match read_place(&place)? {
                Some(place) => write(&place)?,
                None => return Err(NotOffered::NothingToDo),
            },
            _ => String::new(),
        };
        let arguments = fill_all(question.arguments, &place, &[]);
        let program = match question.reading {
            Reading::OldSnapRevisions => Program::Snap,
            Reading::OldPackages => Program::Paccache,
        };
        let answer = start_question(
            program,
            folders.program,
            LONGEST_QUESTION,
            cancel,
            |asked| {
                clear_environment(asked, &self.choose_search_path(row), &[]);
                asked.current_dir(self.root()).args(&arguments);
            },
        );
        let answer = answer.map_err(|error| NotOffered::Unknown(error.to_string()))?;
        read_answer(question.reading, &answer)
            .map_err(|problem| NotOffered::Unknown(format!("{program}: {problem}")))
    }

    fn describe(
        &self,
        row: &OwnerRow,
        folders: &FoldersOfAProgram,
        going: Going,
    ) -> Result<Option<Target>, NotOffered> {
        let Going { extra, shown } = going;
        let Some(place) = folders.locate(row.empties.write(), &extra) else {
            return Ok(None);
        };
        let Some(place) = read_place(&place)? else {
            return Ok(None);
        };
        let also_changes = row.also_changes.iter();
        let also_changes = also_changes
            .filter_map(|folder| folders.locate(folder, &extra))
            .collect();
        let program = write(folders.program)?;
        let uses_sudo = self.uses_sudo_for(row);
        let command_line = CommandLine::fill(row, &write(&place)?, &extra);
        Ok(Some(Target::Owner {
            command: row.command,
            command_line: command_line.list_words(&program, uses_sudo),
            extra,
            also_changes,
            place,
            shown: row.question.as_ref().map(|_| shown),
        }))
    }

    fn explain_missing_rights(&self, row: &OwnerRow, target: &Target) -> Option<String> {
        if !self.uses_sudo_for(row) {
            return None;
        }
        if cfg!(windows) {
            return Some("it needs the rights of the administrator. Open a terminal as administrator, then start Deepwash there".into());
        }
        if self.find_sudo().is_some() {
            return None;
        }
        let words = target.find_command_line().unwrap_or_default();
        let command = write_for_a_person(words.get(1..).unwrap_or_default());
        Some(format!(
            "it needs the rights of the administrator, and no sudo that only the administrator can change was found. As the administrator, run: {command}"
        ))
    }
}

fn read_place(place: &Path) -> Result<Option<PathBuf>, NotOffered> {
    find_real_place(place).map_err(|error| {
        NotOffered::Unknown(format!("'{}' cannot be read: {error}", place.display()))
    })
}

fn write(path: &Path) -> Result<String, NotOffered> {
    path.to_str().map(str::to_string).ok_or_else(|| {
        NotOffered::Unknown(format!(
            "'{}' is not valid text, so no command can name it",
            path.display()
        ))
    })
}
