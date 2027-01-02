use super::written::{Entry, NotAccepted, Surroundings, Uninstaller, read_uninstaller};
use crate::applications::{Application, Identifier, RegistryKey, Source};
use crate::exec::owner::OwnerTools;
use crate::exec::owner::command_line::fill_all;
use crate::exec::owner::table::find_row;
use crate::model::{OwnerCommand, Target};
use crate::safety::System;

const INSTALLER_OF_WINDOWS: &str = r"System32\msiexec.exe";
const NO_KEY: &str = "its key in the registry is not known";
const NO_PACKAGE: &str = "the full name of its package is not known";
const CLOSED: &str = "this run starts no program of this computer";
const NOBODY_ANSWERS: &str = "its uninstaller opens a window and asks there, so a script cannot use it. Start Deepwash in a terminal";

impl OwnerTools {
    pub fn expect_nobody(&mut self) {
        self.nobody_answers = true;
    }

    pub(crate) fn offer_through_windows(
        &self,
        application: &Application,
    ) -> Result<Target, String> {
        if self.is_closed || !self.asks_the_system {
            return Err(CLOSED.into());
        }
        let target = match application.source {
            Source::Store => describe_store_removal(application).ok_or(NO_PACKAGE)?,
            _ => offer_uninstaller(application)?,
        };
        self.check_somebody_answers(target)
    }

    pub(in crate::exec::owner) fn check_somebody_answers(
        &self,
        target: Target,
    ) -> Result<Target, String> {
        let opens_a_window = matches!(
            target,
            Target::Owner {
                command: OwnerCommand::RegisteredUninstaller,
                ..
            }
        );
        if opens_a_window && self.nobody_answers {
            return Err(NOBODY_ANSWERS.into());
        }
        Ok(target)
    }
}

#[cfg(windows)]
fn offer_uninstaller(application: &Application) -> Result<Target, String> {
    super::this_computer::describe_uninstaller_here(application)
}

#[cfg(not(windows))]
fn offer_uninstaller(_application: &Application) -> Result<Target, String> {
    Err(CLOSED.into())
}

pub(in crate::exec::owner) fn describe_uninstaller(
    application: &Application,
    around: &Surroundings,
) -> Result<Target, String> {
    let key = find_key(application).ok_or(NO_KEY)?;
    let mut identifiers = application.identifiers.iter();
    let is_product = identifiers.any(|one| matches!(one, Identifier::ProductCode(_)));
    let text = application.uninstaller.as_deref().unwrap_or_default();
    let entry = Entry {
        key,
        name: &application.name,
        is_product,
        text,
    };
    let uninstaller = read_uninstaller(entry, around);
    let uninstaller = uninstaller.map_err(|problem: NotAccepted| problem.to_string())?;
    let (command, command_line, product) = match uninstaller {
        Uninstaller::Program { file, arguments } => {
            let arguments = Some(arguments).filter(|arguments| !arguments.is_empty());
            let words = [file].into_iter().chain(arguments).collect();
            (OwnerCommand::RegisteredUninstaller, words, None)
        }
        Uninstaller::Product(code) => {
            let row = find_row(OwnerCommand::MsiRemove, System::Windows).ok_or(NO_KEY)?;
            let windows = around.windows.trim_end_matches('\\');
            let program = format!(r"{windows}\{INSTALLER_OF_WINDOWS}");
            let arguments = fill_all(row.arguments, "", &[key.write(), code.clone()]);
            let words = [program].into_iter().chain(arguments).collect();
            (OwnerCommand::MsiRemove, words, Some(code))
        }
    };
    let version = application.version.as_deref().unwrap_or_default();
    Ok(Target::Owner {
        command,
        command_line,
        passed_on: Vec::new(),
        extra: [key.write()].into_iter().chain(product).collect(),
        place: None,
        also_changes: Vec::new(),
        shown: Some(format!("{text}\n{} {version}", application.name)),
    })
}

fn find_key(application: &Application) -> Option<&RegistryKey> {
    let mut identifiers = application.identifiers.iter();
    identifiers.find_map(|identifier| match identifier {
        Identifier::RegistryKey(key) => Some(key),
        _ => None,
    })
}

pub(in crate::exec::owner) fn describe_store_removal(application: &Application) -> Option<Target> {
    let mut identifiers = application.identifiers.iter();
    let package = identifiers.find_map(|identifier| match identifier {
        Identifier::Package(full_name) => Some(full_name.clone()),
        _ => None,
    })?;
    Some(Target::Owner {
        command: OwnerCommand::StoreRemove,
        command_line: Vec::new(),
        passed_on: Vec::new(),
        extra: vec![package.clone()],
        place: None,
        also_changes: Vec::new(),
        shown: Some(package),
    })
}
