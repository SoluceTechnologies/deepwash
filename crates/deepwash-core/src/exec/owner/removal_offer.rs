use super::answer::{Going, accepts_values};
use super::ask::write_as_text;
use super::command_line::CommandLine;
use super::folders::{OwnerFolders, add_its_end};
use super::removal_question::Asked;
use super::table::find_row;
use super::{NotOffered, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::safety::System;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoRemoval {
    NoProgram(&'static str),
    NotInstalled,
    OnlyForTheAdministrator,
    Unknown(String),
}

impl From<NotOffered> for NoRemoval {
    fn from(problem: NotOffered) -> Self {
        match problem {
            NotOffered::NoProgram | NotOffered::NothingToDo => Self::NotInstalled,
            NotOffered::Unknown(cause) => Self::Unknown(cause),
        }
    }
}

pub(crate) struct Wanted {
    pub name: String,
    pub installation: Option<String>,
    pub what_is_known: Option<String>,
}

impl Wanted {
    fn list_values(&self) -> Vec<String> {
        let installation = self.installation.iter().cloned();
        [self.name.clone()]
            .into_iter()
            .chain(installation)
            .collect()
    }
}

impl OwnerTools {
    pub(crate) fn offer_removal(
        &self,
        (command, system): (OwnerCommand, System),
        wanted: &Wanted,
        folders: &OwnerFolders,
        cancel: &CancelToken,
    ) -> Result<OwnerOffer, NoRemoval> {
        let row = find_row(command, system).filter(|row| row.command.uninstalls());
        let row = row.ok_or(NoRemoval::NoProgram(command.name()))?;
        let program = self.find_program(row);
        let program = program.ok_or(NoRemoval::NoProgram(row.program))?;
        let values = wanted.list_values();
        if !accepts_values(row, &values) {
            return Err(NoRemoval::Unknown(format!(
                "'{}' is not a name that may be given to {}",
                wanted.name, row.program
            )));
        }
        let going = match (&row.question, &wanted.what_is_known) {
            (Some(question), _) => {
                let asked = Asked {
                    row,
                    question,
                    program: &program,
                    wanted: &wanted.name,
                    sudo: None,
                };
                self.ask_what_goes(&asked, cancel)?
            }
            (None, Some(known)) => Going {
                values,
                compared: known.clone(),
                told: vec![wanted.name.clone()],
            },
            (None, None) => return Err(NoRemoval::NotInstalled),
        };
        let program_as_text = write_as_text(&program)?;
        let command_line = CommandLine::fill(row, "", &going.values);
        let also = row.also_changes.iter();
        let also = also.filter_map(|folder| folders.locate(folder, self.root(), &going.values));
        let target = Target::Owner {
            command: row.command,
            command_line: command_line.list_words(&program_as_text, self.uses_sudo_for(row)),
            passed_on: self.list_passed_on(row),
            also_changes: also.flat_map(add_its_end).collect(),
            extra: going.values,
            place: None,
            shown: Some(going.compared),
        };
        Ok(OwnerOffer {
            row,
            why_it_cannot_run: self.explain_why_it_cannot_run(row, &program, &target),
            target,
            what_goes: going.told,
        })
    }
}
