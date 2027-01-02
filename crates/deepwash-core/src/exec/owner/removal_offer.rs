use super::answer::{Going, accepts_values};
use super::folders::OwnerFolders;
use super::removal_question::Asked;
use super::table::find_row;
use super::{NotOffered, OwnerError, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand};
use crate::safety::System;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoRemoval {
    NoProgram(&'static str),
    NotInstalled,
    Unknown(String),
}

impl From<NotOffered> for NoRemoval {
    fn from(problem: NotOffered) -> Self {
        match problem {
            NotOffered::NoProgram | NotOffered::NothingToDo => Self::NotInstalled,
            NotOffered::NoPlace(folder) => {
                let folder = folder.display();
                Self::Unknown(format!("its folder '{folder}' does not exist"))
            }
            NotOffered::LeftToItsAccount(cause) | NotOffered::Unknown(cause) => {
                Self::Unknown(cause)
            }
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
        if self.leaves_to_its_account(row) {
            return Err(NoRemoval::Unknown(OwnerError::LeftToItsAccount.to_string()));
        }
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
                    is_right_before: false,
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
        let target = self.write_target(row, &program, folders, (None, &going))?;
        Ok(OwnerOffer {
            row,
            why_it_cannot_run: self.explain_why_it_cannot_run(row, &target),
            target,
            what_goes: going.told,
            known_size: None,
        })
    }
}
