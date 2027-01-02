use std::path::Path;

use super::OwnerTools;
use super::answer::{Going, accepts_values, read_answer};
use super::ask::{Question, write_as_text};
use super::command_line::fill_all;
use super::private_folder::PrivateFolder;
use super::removal_offer::NoRemoval;
use super::row::{OwnerQuestion, OwnerRow, PRIVATE_FOLDER, Reading, RemovalForm};
use crate::exec::probe::Program;
use crate::model::CancelToken;

const NOTHING_TO_DO: &str = "Nothing to do.";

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
    ) -> Result<(Going, Option<PrivateFolder>), NoRemoval> {
        let Asked { row, question, .. } = *asked;
        let is_administrator = self.is_administrator || asked.sudo.is_some();
        if question.needs_administrator && !is_administrator {
            return Ok((self.ask_rpm_what_goes(asked.wanted, cancel)?, None));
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
            answers_by_failing: false,
            search_path: self.choose_search_path(row),
        };
        let answer = self.ask(own, cancel);
        let answer = answer.map_err(|error| NoRemoval::Unknown(error.to_string()))?;
        let fail = |problem: String| NoRemoval::Unknown(format!("{name}: {problem}"));
        let answer = match (question.answers_in_a_file, &folder) {
            (Some(file), Some(folder)) => match folder.read(file).map_err(&fail)? {
                Some(answer) => answer,
                None if says_nothing_to_do(&answer) => return Err(NoRemoval::NotInstalled),
                None => return Err(fail("it stored no transaction".into())),
            },
            _ => answer,
        };
        let going = read_answer(question.reading, &answer, asked.wanted);
        let going = going.map_err(|problem| fail(problem.into()))?;
        let going = going.into_iter().next().ok_or(NoRemoval::NotInstalled)?;
        if accepts_values(row, &going.values) {
            return Ok((going, folder));
        }
        Err(fail("its answer holds a name in a strange form".into()))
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

fn says_nothing_to_do(answer: &[u8]) -> bool {
    let text = String::from_utf8_lossy(answer);
    text.lines().any(|line| line.trim() == NOTHING_TO_DO)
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
