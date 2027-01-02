use std::path::Path;

use super::answer::{Going, accepts_values, read_answer};
use super::ask::{LONGEST_QUESTION, write_as_text};
use super::command_line::fill_all;
use super::environment::clear_environment;
use super::private_folder::PrivateFolder;
use super::removal_offer::NoRemoval;
use super::row::{OwnerQuestion, OwnerRow, PRIVATE_FOLDER, Reading, RemovalForm};
use super::{OwnerError, OwnerTools};
use crate::exec::probe::{Program, start_question};
use crate::model::CancelToken;

pub(super) struct Asked<'a> {
    pub row: &'a OwnerRow,
    pub question: &'a OwnerQuestion,
    pub program: &'a Path,
    pub wanted: &'a str,
    pub sudo: Option<&'a Path>,
}

impl OwnerTools {
    pub(super) fn ask_what_goes(
        &self,
        asked: &Asked,
        cancel: &CancelToken,
    ) -> Result<Going, NoRemoval> {
        let Asked { row, question, .. } = *asked;
        let is_administrator = self.is_administrator || asked.sudo.is_some();
        if question.needs_administrator && !is_administrator {
            return Err(NoRemoval::OnlyForTheAdministrator);
        }
        let Reading::Removal(form) = question.reading else {
            return Err(NoRemoval::NotInstalled);
        };
        let folder = self.make_private_folder(question)?;
        let arguments = list_arguments(asked, folder.as_ref(), is_administrator)?;
        let limits = (LONGEST_QUESTION, question.code_of_an_answer);
        let name = name_program(form);
        let file = asked.sudo.unwrap_or(asked.program);
        let answer = start_question(name, file, limits, cancel, |command| {
            clear_environment(command, &self.choose_search_path(row));
            command
                .envs(question.variables.iter().copied())
                .current_dir(self.root())
                .args(arguments);
        });
        let answer = answer.map_err(|error| NoRemoval::Unknown(error.to_string()))?;
        let fail = |problem| NoRemoval::Unknown(format!("{name}: {problem}"));
        let going = read_answer(question.reading, &answer, asked.wanted).map_err(fail)?;
        let going = going.into_iter().next().ok_or(NoRemoval::NotInstalled)?;
        if accepts_values(row, &going.values) {
            return Ok(going);
        }
        Err(fail("its answer holds a name in a strange form"))
    }

    pub(super) fn ask_again_with_its_rights(
        &self,
        row: &OwnerRow,
        program: &Path,
        (values, shown): (&[String], Option<&str>),
    ) -> Result<(), OwnerError> {
        let question = row.question.as_ref();
        let question = question.filter(|question| question.is_asked_again_with_its_rights);
        let Some((question, wanted)) = question.zip(values.first()) else {
            return Ok(());
        };
        if !self.uses_sudo_for(row) {
            return Ok(());
        }
        let sudo = self.find_sudo().ok_or(OwnerError::Changed)?;
        let asked = Asked {
            row,
            question,
            program,
            wanted,
            sudo: Some(&sudo),
        };
        match self.ask_what_goes(&asked, &CancelToken::new()) {
            Ok(going) if going.values == values && Some(going.compared.as_str()) == shown => Ok(()),
            Err(NoRemoval::Unknown(cause)) => Err(OwnerError::NotAskedAgain(cause)),
            Ok(_) | Err(_) => Err(OwnerError::Changed),
        }
    }

    fn make_private_folder(
        &self,
        question: &OwnerQuestion,
    ) -> Result<Option<PrivateFolder>, NoRemoval> {
        let mut arguments = question.arguments.iter();
        if !arguments.any(|argument| argument.contains(PRIVATE_FOLDER)) {
            return Ok(None);
        }
        let folder = PrivateFolder::make(self.is_administrator);
        folder.map(Some).map_err(|error| {
            NoRemoval::Unknown(format!(
                "no temporary folder could be made for its question: {error}"
            ))
        })
    }
}

fn list_arguments(
    asked: &Asked,
    folder: Option<&PrivateFolder>,
    is_administrator: bool,
) -> Result<Vec<String>, NoRemoval> {
    let folder = folder.map(|folder| write_as_text(folder.path()));
    let folder = folder.transpose()?.unwrap_or_default();
    let first = asked.question.first_for_the_administrator.iter();
    let first = first.filter(|_| is_administrator);
    let own: Vec<&str> = first.chain(asked.question.arguments).copied().collect();
    let own = fill_all(&own, "", &[asked.wanted.to_string()]).into_iter();
    let own = own.map(|argument| argument.replace(PRIVATE_FOLDER, &folder));
    let mut arguments = Vec::new();
    if asked.sudo.is_some() {
        arguments = vec!["-n".into(), "--".into(), write_as_text(asked.program)?];
    }
    arguments.extend(own);
    Ok(arguments)
}

fn name_program(form: RemovalForm) -> Program {
    match form {
        RemovalForm::Apt => Program::AptGet,
        RemovalForm::Dnf => Program::Dnf,
        RemovalForm::Zypper => Program::Zypper,
        RemovalForm::Pacman => Program::Pacman,
        RemovalForm::Snap => Program::Snap,
    }
}
