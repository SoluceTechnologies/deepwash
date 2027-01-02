use deepwash_core::exec::{
    InstallSource, InstalledProgram, NoAnswer, OwnerTools, ask_for_the_newest_version,
    find_installed_program, write_with_variables,
};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::is_elevated_by_sudo;
use deepwash_core::update::{PROJECT, Version, choose_newest};

use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::{Document, UpdateEntry};
use crate::out::text::{describe_installed, describe_newest};

const WITH_APT: &str = "sudo apt-get update && sudo apt-get install --only-upgrade deepwash";

pub struct UpdateReport {
    pub installed: Version,
    pub program: InstalledProgram,
    pub newest: Option<Version>,
}

pub fn show_update(cancel: &CancelToken, console: &mut Console) -> Result<Exit, Failure> {
    if is_elevated_by_sudo() {
        return Err(Failure::refused(
            "'update' does not run with sudo, because it only asks and changes nothing. Run the same command without sudo",
        ));
    }
    let installed = env!("CARGO_PKG_VERSION");
    let installed = Version::read(installed).ok_or_else(|| {
        let message = format!("this version has an unusual number, {installed}, so no other one can be compared with it");
        Failure::new(Exit::SomeFailed, message)
    })?;
    let mut report = UpdateReport {
        installed,
        program: find_installed_program(cancel),
        newest: None,
    };
    if !console.writes_json {
        console.deliver(&describe_installed(&report), Exit::Success);
    }
    let problem = match ask(&installed, cancel) {
        Ok(newest) => {
            report.newest = Some(newest);
            None
        }
        Err(problem) => Some(problem),
    };
    if let Some(problem) = &problem {
        console.report_problem(problem);
    }
    let exit = problem
        .as_ref()
        .map_or(Exit::Success, |problem| problem.exit);
    if !console.writes_json {
        return Ok(console.deliver(&describe_newest(&report), exit));
    }
    let document = Document {
        cancelled: exit == Exit::Cancelled,
        errors: problem.iter().map(Into::into).collect(),
        update: Some(UpdateEntry::from(&report)),
        ..Document::new(Some("update"))
    };
    Ok(console.deliver_document(&document, exit))
}

fn ask(installed: &Version, cancel: &CancelToken) -> Result<Version, Failure> {
    let answer = ask_for_the_newest_version(&OwnerTools::of_this_computer(), cancel);
    let answer = answer.map_err(|error| {
        let exit = match error {
            NoAnswer::Cancelled => Exit::Cancelled,
            NoAnswer::NoCurl | NoAnswer::Failed(_) => Exit::Unavailable,
        };
        Failure::new(exit, error)
    })?;
    choose_newest(&answer, installed).map_err(|error| Failure::new(Exit::Unavailable, error))
}

impl UpdateReport {
    pub fn find_newer(&self) -> Option<&Version> {
        self.newest
            .as_ref()
            .filter(|newest| **newest > self.installed)
    }

    pub fn write_command(&self) -> Option<String> {
        let newer = self.find_newer()?;
        let source = self.program.source.as_ref().ok()?;
        let write = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(ToString::to_string).collect();
            Some(write_with_variables(&words, &[]))
        };
        match source {
            InstallSource::Cargo(root) => {
                let root = root.to_string_lossy();
                let start = ["cargo", "install", "--locked", "--root", &root];
                let version = newer.to_string();
                let from_git = ["--git", PROJECT, "--tag", &version];
                let from_git = if newer.is_a_beta() {
                    &from_git[..]
                } else {
                    &[]
                };
                write(&[&start, from_git, &["deepwash"]].concat())
            }
            _ if newer.is_a_beta() => None,
            InstallSource::Apt => Some(WITH_APT.into()),
            InstallSource::Homebrew(formula) => write(&["brew", "upgrade", formula]),
            InstallSource::AnotherPackage(_) | InstallSource::ByHand => None,
        }
    }
}

#[cfg(test)]
mod tests;
