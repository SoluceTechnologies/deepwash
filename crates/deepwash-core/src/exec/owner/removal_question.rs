use std::path::Path;

use super::answer::{Going, accepts_values, read_answer};
use super::ask::{Question, write_as_text};
use super::command_line::fill_all;
use super::fits::fits_what_was_shown;
use super::private_folder::PrivateFolder;
use super::removal_offer::NoRemoval;
use super::row::{OwnerQuestion, OwnerRow, PRIVATE_FOLDER, Reading, RemovalForm};
use super::still_installed::is_among;
use super::{OwnerError, OwnerTools};
use crate::exec::probe::Program;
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
        let arguments = list_arguments(asked, folder.as_ref())?;
        let name = name_program(form);
        let own = Question {
            name,
            file: asked.sudo.unwrap_or(asked.program),
            arguments,
            variables: question.variables,
            code_of_an_answer: question.code_of_an_answer,
            search_path: self.choose_search_path(row),
        };
        let answer = self.ask(own, cancel);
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
            Ok(going) => self.compare_again(row, shown.unwrap_or_default(), &going),
            Err(NoRemoval::Unknown(cause)) => Err(OwnerError::NotAskedAgain(cause)),
            Err(_) => Err(OwnerError::Changed),
        }
    }

    fn compare_again(&self, row: &OwnerRow, shown: &str, going: &Going) -> Result<(), OwnerError> {
        if going.compared == shown {
            return Ok(());
        }
        let source = row.command.find_source().ok_or(OwnerError::Changed)?;
        let installed = self.list_installed_packages(source, &CancelToken::new());
        let installed = installed.map_err(OwnerError::NotAskedAgain)?;
        let is_still_installed = |name: &str| is_among(&installed, source, name);
        if fits_what_was_shown(shown, &going.compared, &is_still_installed) {
            return Ok(());
        }
        Err(OwnerError::Changed)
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

fn list_arguments(asked: &Asked, folder: Option<&PrivateFolder>) -> Result<Vec<String>, NoRemoval> {
    let folder = folder.map(|folder| write_as_text(folder.path()));
    let folder = folder.transpose()?.unwrap_or_default();
    let of_the_command = asked.row.arguments.iter();
    let of_the_command = of_the_command.filter(|_| asked.question.ends_with_the_command);
    let own = asked.question.arguments.iter().chain(of_the_command);
    let own: Vec<&str> = own.copied().collect();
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
