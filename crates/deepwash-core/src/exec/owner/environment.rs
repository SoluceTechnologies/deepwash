use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use super::OwnerTools;
use super::error::OwnerError;
use super::row::OwnerRow;
use crate::platform::AccountEntry;
use crate::safety::System;

const ENGLISH: &str = "C.UTF-8";
const KEPT_ON_UNIX: &[&str] = &["HOME", "LOGNAME", "TMPDIR", "USER"];
const KEPT_ON_WINDOWS: &[&str] = &[
    "APPDATA",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "ProgramData",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERNAME",
    "USERPROFILE",
];

pub(super) type Variables = Vec<(&'static str, OsString)>;

pub(in crate::exec) struct Environment(Variables);

pub(in crate::exec) enum RunBy<'entry> {
    ThePerson,
    Root(Option<&'entry AccountEntry>),
}

impl Environment {
    pub fn of_sudo(search_path: OsString) -> Self {
        Self(vec![("PATH", search_path), ("LC_ALL", ENGLISH.into())])
    }

    pub fn choose(
        run_by: RunBy,
        of_the_person: &[(&'static str, OsString)],
        search_path: OsString,
    ) -> Option<Self> {
        let mut chosen = Self::of_sudo(search_path);
        match run_by {
            RunBy::ThePerson => chosen.0.extend_from_slice(of_the_person),
            RunBy::Root(entry) => {
                let AccountEntry { name, home } = entry?;
                chosen.0.extend([
                    ("HOME", home.clone().into_os_string()),
                    ("LOGNAME", name.clone()),
                    ("USER", name.clone()),
                ]);
            }
        }
        Some(chosen)
    }

    pub fn add(&mut self, name: &'static str, value: OsString) {
        self.0.push((name, value));
    }

    pub fn replace_that_of(&self, command: &mut Command) {
        let variables = self.0.iter().map(|(name, value)| (name, value));
        command.env_clear().envs(variables);
    }
}

impl OwnerTools {
    pub(super) fn choose_environment(&self, row: &OwnerRow) -> Result<Environment, OwnerError> {
        self.choose_environment_with(self.choose_search_path(row))
    }

    pub(super) fn choose_environment_of_a_listing(&self) -> Result<Environment, OwnerError> {
        let search_path = self.system_programs.write_search_path();
        self.choose_environment_of_a_question(search_path, self.root())
    }

    pub(super) fn choose_environment_of_a_question(
        &self,
        search_path: OsString,
        home_for_a_person: &Path,
    ) -> Result<Environment, OwnerError> {
        let mut environment = self.choose_environment_with(search_path)?;
        if !self.acts_as_root() {
            environment.add("HOME", home_for_a_person.into());
        }
        Ok(environment)
    }

    pub(super) fn choose_environment_with(
        &self,
        search_path: OsString,
    ) -> Result<Environment, OwnerError> {
        let run_by = if self.acts_as_root() {
            RunBy::Root(self.entry_of_root.as_ref())
        } else {
            RunBy::ThePerson
        };
        Environment::choose(run_by, &self.kept, search_path).ok_or(OwnerError::NoEntryOfRoot)
    }
}

pub(super) fn read_kept() -> Variables {
    let names = match System::CURRENT {
        System::Windows => KEPT_ON_WINDOWS,
        System::Linux | System::MacOs => KEPT_ON_UNIX,
    };
    let names = names.iter();
    names
        .filter_map(|name| Some((*name, env::var_os(name)?)))
        .collect()
}
