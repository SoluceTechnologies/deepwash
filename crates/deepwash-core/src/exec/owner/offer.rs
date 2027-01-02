use std::path::{Path, PathBuf};

use super::OwnerTools;
use super::answer::{Answer, Going};
use super::ask::{not_located, read_place, write_as_text};
use super::command_line::{CommandLine, write_for_a_person};
use super::folders::{OwnerFolders, add_its_end, is_in_the_home, was_never_made};
use super::row::OwnerRow;
use super::table::find_row;
use crate::model::{CancelToken, OwnerCommand, Size, Target};
use crate::safety::System;

pub(crate) struct OwnerOffer {
    pub row: &'static OwnerRow,
    pub target: Target,
    pub what_goes: Vec<String>,
    pub why_it_cannot_run: Option<String>,
    pub known_size: Option<Size>,
}

#[derive(Default)]
pub(crate) struct Offers {
    pub found: Vec<OwnerOffer>,
    pub left_alone: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NotOffered {
    NoProgram,
    NothingToDo,
    NoPlace(PathBuf),
    Unknown(String),
}

impl OwnerTools {
    pub(crate) fn has_program(&self, command: OwnerCommand, system: System) -> bool {
        find_row(command, system).is_some_and(|row| {
            self.find_program(row).is_some() || self.asks_the_system && !row.starts_a_program()
        })
    }

    #[cfg(all(test, any(target_os = "linux", windows)))]
    pub(crate) fn offer(
        &self,
        command: OwnerCommand,
        system: System,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<Vec<OwnerOffer>, NotOffered> {
        let offers = self.search(command, system, folders, cancel)?;
        if offers.found.is_empty() {
            return Err(NotOffered::NothingToDo);
        }
        Ok(offers.found)
    }

    pub(crate) fn search(
        &self,
        command: OwnerCommand,
        system: System,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<Offers, NotOffered> {
        let row = find_row(command, system).ok_or(NotOffered::NoProgram)?;
        #[cfg(windows)]
        if self.asks_the_system && !row.starts_a_program() {
            return Ok(Offers {
                found: self.offer_the_recycle_bin(row, folders)?,
                ..Offers::default()
            });
        }
        let program = self.find_program(row).ok_or(NotOffered::NoProgram)?;
        let place = folders.locate(row.empties.write(), self.root(), &[]);
        let why_it_cannot_run = self
            .explain_untrusted_program(&program)
            .or_else(|| place.and_then(|place| self.explain_untrusted_place(row, &place)));
        let may_ask = !self.is_administrator || why_it_cannot_run.is_none();
        let answer = match &row.question {
            Some(question) if may_ask => self.ask(row, question, &program, folders, cancel)?,
            _ => Answer {
                going: vec![Going::default()],
                left_alone: Vec::new(),
            },
        };
        let mut offers = Offers {
            left_alone: answer.left_alone,
            ..Offers::default()
        };
        for going in answer.going {
            match self.describe(row, &program, folders, &going) {
                Ok(target) => offers.found.push(OwnerOffer {
                    row,
                    why_it_cannot_run: why_it_cannot_run
                        .clone()
                        .or_else(|| self.explain_missing_rights(row, &target)),
                    target,
                    what_goes: going.told,
                    known_size: None,
                }),
                Err(NotOffered::NoPlace(folder))
                    if is_in_the_home(row.empties.write()) && was_never_made(&folder) => {}
                Err(NotOffered::NoPlace(file)) if !row.empties_a_folder() => {
                    let told = going.told.join(", ");
                    let file = file.display();
                    let reason = format!("{told}: its file '{file}' does not exist");
                    offers.missing.push(reason);
                }
                Err(reason) => return Err(reason),
            }
        }
        if offers.found.is_empty() && offers.left_alone.is_empty() && offers.missing.is_empty() {
            return Err(NotOffered::NothingToDo);
        }
        Ok(offers)
    }

    fn describe(
        &self,
        row: &OwnerRow,
        program: &Path,
        folders: &OwnerFolders,
        going: &Going,
    ) -> Result<Target, NotOffered> {
        let locate = |pattern: &str| folders.locate(pattern, self.root(), &going.values);
        let place = locate(row.empties.write()).ok_or_else(not_located)?;
        let place = read_place(&place)?;
        let also_changes = row.also_changes.iter().filter_map(|folder| locate(folder));
        let program = write_as_text(program)?;
        let command_line = CommandLine::fill(row, &write_as_text(&place)?, &going.values);
        Ok(Target::Owner {
            command: row.command,
            command_line: command_line.list_words(&program, self.uses_sudo_for(row)),
            passed_on: self.list_passed_on(row),
            extra: going.values.clone(),
            also_changes: also_changes.flat_map(add_its_end).collect(),
            place: Some(place),
            shown: row.question.as_ref().map(|_| going.compared.clone()),
        })
    }

    fn explain_missing_rights(&self, row: &OwnerRow, target: &Target) -> Option<String> {
        if !row.needs_administrator || self.is_administrator {
            return None;
        }
        if row.system == System::Windows {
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
