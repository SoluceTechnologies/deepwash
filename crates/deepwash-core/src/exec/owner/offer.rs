use std::path::{Path, PathBuf};

use super::OwnerTools;
use super::answer::Going;
use super::ask::{read_place, write_as_text};
use super::command_line::{CommandLine, write_by_hand};
use super::folders::{OwnerFolders, add_its_end};
use super::row::OwnerRow;
use super::table::find_row;
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::safety::System;

pub(crate) struct OwnerOffer {
    pub row: &'static OwnerRow,
    pub target: Target,
    pub what_goes: Vec<String>,
    pub why_it_cannot_run: Option<String>,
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
        let row = find_row(command, system).filter(|row| !row.command.uninstalls());
        let row = row.ok_or(NotOffered::NoProgram)?;
        let program = self.find_program(row).ok_or(NotOffered::NoProgram)?;
        let going = match &row.question {
            Some(question) => {
                self.ask_about_its_folder(row, question, &program, folders, cancel)?
            }
            None => vec![Going::default()],
        };
        let mut offers = Vec::new();
        for going in going {
            if let Some(target) = self.describe(row, &program, folders, &going)? {
                offers.push(OwnerOffer {
                    row,
                    why_it_cannot_run: self.explain_why_it_cannot_run(row, &program, &target),
                    target,
                    what_goes: going.told,
                });
            }
        }
        if offers.is_empty() {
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
    ) -> Result<Option<Target>, NotOffered> {
        let locate = |pattern: &str| folders.locate(pattern, self.root(), &going.values);
        let Some(place) = locate(row.empties.write()) else {
            return Ok(None);
        };
        let Some(place) = read_place(&place)? else {
            return Ok(None);
        };
        let target = self.write_target(row, program, folders, (Some(place), going))?;
        Ok(Some(target))
    }

    pub(super) fn write_target(
        &self,
        row: &OwnerRow,
        program: &Path,
        folders: &OwnerFolders,
        (place, going): (Option<PathBuf>, &Going),
    ) -> Result<Target, NotOffered> {
        let locate = |pattern: &&str| folders.locate(pattern, self.root(), &going.values);
        let also_changes = row.also_changes.iter().filter_map(locate);
        let program = write_as_text(program)?;
        let written_place = place.as_deref().map(write_as_text).transpose()?;
        let command_line =
            CommandLine::fill(row, &written_place.unwrap_or_default(), &going.values);
        let is_shown = row.question.is_some() || row.command.uninstalls();
        Ok(Target::Owner {
            command: row.command,
            command_line: command_line.list_words(&program, self.uses_sudo_for(row)),
            passed_on: self.list_passed_on(row),
            extra: going.values.clone(),
            also_changes: also_changes.flat_map(add_its_end).collect(),
            place,
            shown: is_shown.then(|| going.compared.clone()),
        })
    }

    pub(super) fn explain_why_it_cannot_run(
        &self,
        row: &OwnerRow,
        program: &Path,
        target: &Target,
    ) -> Option<String> {
        if !self.is_trusted(program) {
            return Some(format!(
                "another account than the one of the administrator can change {}, or a folder or a link on its way, so Deepwash does not start it as the administrator. Run it from your own account",
                program.display()
            ));
        }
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
        let words = words.get(1..).unwrap_or_default();
        let command = write_by_hand(row, words, target.list_packages_that_go());
        Some(format!(
            "it needs the rights of the administrator, and no sudo that only the administrator can change was found. As the administrator, run: {command}"
        ))
    }
}
