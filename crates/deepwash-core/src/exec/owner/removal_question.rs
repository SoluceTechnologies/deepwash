use std::fs::{self, File};
use std::path::{Path, PathBuf};

use super::OwnerTools;
use super::answer::{Going, accepts_values, read_answer};
use super::ask::{Question, write_as_text};
use super::command_line::{HOME_OF_ROOT, fill_all};
use super::environment::Environment;
use super::private_folder::PrivateFolder;
use super::removal_offer::NoRemoval;
use super::row::{AskedAgain, OwnerQuestion, OwnerRow, PRIVATE_FOLDER, Reading, RemovalForm};
use crate::exec::probe::Program;
use crate::model::CancelToken;

const NOTHING_TO_DO: &str = "Nothing to do.";

pub(super) struct Asked<'a> {
    pub row: &'a OwnerRow,
    pub question: &'a OwnerQuestion,
    pub program: &'a Path,
    pub wanted: &'a str,
    pub sudo: Option<&'a Path>,
    pub is_right_before: bool,
}

impl OwnerTools {
    pub(super) fn ask_what_goes(
        &self,
        asked: &Asked,
        cancel: &CancelToken,
    ) -> Result<Going, NoRemoval> {
        let Asked { row, question, .. } = *asked;
        if question.asked_again == AskedAgain::InPlaceOfRpm && !asked.is_right_before {
            return self.ask_rpm_what_goes(asked.wanted, cancel);
        }
        let Reading::Removal(form) = question.reading else {
            return Err(NoRemoval::NotInstalled);
        };
        if let Some(file) = self.find_unreadable_settings(question) {
            let file = file.display();
            return Err(NoRemoval::Unknown(format!(
                "this account cannot read '{file}', so the answer could be another one than that of the administrator"
            )));
        }
        let folder = self.make_private_folder(question)?;
        let arguments = list_arguments(asked, folder.as_ref())?;
        let name = name_program(form);
        let search_path = self.choose_search_path(row);
        let environment = if asked.sudo.is_some() {
            Ok(Environment::of_sudo(search_path))
        } else {
            let home_for_a_person = folder.as_ref().map_or(self.root(), PrivateFolder::path);
            self.choose_environment_of_a_question(search_path, home_for_a_person)
        };
        let environment = environment.map_err(|error| NoRemoval::Unknown(error.to_string()))?;
        let own = Question {
            name,
            file: asked.sudo.unwrap_or(asked.program),
            arguments,
            answers_by_failing: false,
            environment: &environment,
        };
        let answer = self.ask(own, cancel);
        let answer = answer.map_err(|error| NoRemoval::Unknown(error.to_string()))?;
        let fail = |problem: String| NoRemoval::Unknown(format!("{name}: {problem}"));
        let answer = match (question.answers_in_a_file, &folder) {
            (Some(file), Some(folder)) => match folder.read(file).map_err(fail)? {
                Some(answer) => answer,
                None if says_nothing_to_do(&answer) => return Err(NoRemoval::NotInstalled),
                None => return Err(fail("it stored no transaction".into())),
            },
            _ => answer,
        };
        let going = read_answer(question.reading, &answer, asked.wanted);
        let going = going.map_err(|problem| fail(problem.into()))?;
        let going = going
            .going
            .into_iter()
            .next()
            .ok_or(NoRemoval::NotInstalled)?;
        if accepts_values(row, &going.values) {
            return Ok(going);
        }
        Err(fail("its answer holds a name in a strange form".into()))
    }

    fn find_unreadable_settings(&self, question: &OwnerQuestion) -> Option<PathBuf> {
        let settings = question.settings?.split('/');
        let settings = settings.fold(self.root().to_path_buf(), |path, name| path.join(name));
        find_unreadable(&settings)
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

fn find_unreadable(path: &Path) -> Option<PathBuf> {
    let Ok(found) = fs::metadata(path) else {
        let is_there = path.symlink_metadata().is_ok();
        return is_there.then(|| path.to_path_buf());
    };
    if found.is_file() {
        return File::open(path).is_err().then(|| path.to_path_buf());
    }
    if !found.is_dir() {
        return None;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return Some(path.to_path_buf());
    };
    if path.is_symlink() {
        return None;
    }
    entries.into_iter().find_map(|entry| match entry {
        Ok(entry) => find_unreadable(&entry.path()),
        Err(_) => Some(path.to_path_buf()),
    })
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
        arguments = vec![
            HOME_OF_ROOT.into(),
            "-n".into(),
            "--".into(),
            write_as_text(asked.program)?,
        ];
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
