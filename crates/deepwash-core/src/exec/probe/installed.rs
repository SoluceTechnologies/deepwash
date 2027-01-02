use std::env;
use std::ffi::{OsStr, OsString};
use std::process::Command;
use std::time::Duration;

use super::{ProbeError, Program};
use crate::exec::owner::{Environment, OwnerError, RunBy, SystemPrograms, read_entry_of_root};
use crate::platform::{AccountEntry, is_elevated};

const END_OF_OPTIONS: &str = "--";
const MARKS_IN_A_PACKAGE: &[u8] = b"+-._:@";
const KEPT_VARIABLES: [&str; 8] = [
    "DBUS_SESSION_BUS_ADDRESS",
    "HOME",
    "LOGNAME",
    "SystemRoot",
    "TMPDIR",
    "USER",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
];
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT_FOR_ONE_BUNDLE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Files {
    None,
    Many,
    One,
    Packages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CodeWhenUnowned {
    None,
    Exactly(i32),
    Any,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Question {
    pub(super) program: Program,
    pub(super) arguments: &'static [&'static str],
    pub(super) files: Files,
    pub(super) unowned_files: CodeWhenUnowned,
    pub(crate) longest_wait: Duration,
}

impl Question {
    pub(super) const fn about_everything(
        program: Program,
        arguments: &'static [&'static str],
    ) -> Self {
        Self {
            program,
            arguments,
            files: Files::None,
            unowned_files: CodeWhenUnowned::None,
            longest_wait: LONGEST_WAIT,
        }
    }

    pub fn name(&self) -> String {
        let first = self.arguments.first().copied().unwrap_or_default();
        format!("{} {first}", self.program)
    }

    pub(super) fn write_arguments<'a>(&self, files: &[&'a OsStr]) -> Vec<&'a OsStr> {
        let takes_many = matches!(self.files, Files::Many | Files::Packages);
        let end_of_options = takes_many.then_some(END_OF_OPTIONS);
        let fixed = self.arguments.iter().copied().chain(end_of_options);
        fixed.map(OsStr::new).chain(files.iter().copied()).collect()
    }

    pub(super) fn accepts(&self, code: i32) -> bool {
        match self.unowned_files {
            CodeWhenUnowned::None => false,
            CodeWhenUnowned::Exactly(known) => code == known,
            CodeWhenUnowned::Any => code > 0,
        }
    }

    pub(super) fn find_risky_file<'a>(&self, files: &[&'a OsStr]) -> Option<&'a OsStr> {
        let has_usual_count = match self.files {
            Files::None => files.is_empty(),
            Files::Many | Files::Packages => !files.is_empty(),
            Files::One => files.len() == 1,
        };
        if !has_usual_count {
            return Some(OsStr::new("another number of files"));
        }
        let is_plain = match self.files {
            Files::Packages => is_plain_package,
            Files::None | Files::Many | Files::One => is_plain_path,
        };
        files.iter().find(|file| !is_plain(file)).copied()
    }
}

fn is_plain_path(file: &OsStr) -> bool {
    let has_control_character = file.as_encoded_bytes().iter().any(u8::is_ascii_control);
    file.as_encoded_bytes().starts_with(b"/") && !has_control_character
}

fn is_plain_package(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    let is_allowed = |byte: &u8| byte.is_ascii_alphanumeric() || MARKS_IN_A_PACKAGE.contains(byte);
    let begins_plainly = name
        .first()
        .is_some_and(|first| first.is_ascii_alphanumeric() || *first == b'_');
    begins_plainly && name.iter().all(is_allowed)
}

const fn about_files_of_packages(program: Program, arguments: &'static [&'static str]) -> Question {
    Question {
        files: Files::Packages,
        ..Question::about_everything(program, arguments)
    }
}

pub(crate) const DEBIAN_FILES: Question =
    about_files_of_packages(Program::DpkgQuery, &["--listfiles"]);

pub(crate) const RPM_FILES: Question =
    about_files_of_packages(Program::Rpm, &["--query", "--list"]);

pub(crate) const PACMAN_FILES: Question =
    about_files_of_packages(Program::Pacman, &["--query", "--list", "--quiet"]);

pub(crate) const DEBIAN_PACKAGES: Question = Question::about_everything(
    Program::DpkgQuery,
    &[
        "--show",
        r"--showformat=${binary:Package}\t${Version}\t${Installed-Size}\t${db:Status-Status}\t${Essential}\t${Protected}\t${Priority}\t${Maintainer}\n",
    ],
);

pub(crate) const DEBIAN_OWNERS: Question = Question {
    program: Program::DpkgQuery,
    arguments: &["--search"],
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Exactly(1),
    longest_wait: LONGEST_WAIT,
};

pub(crate) const DEBIAN_PACKAGES_CHOSEN_BY_HAND: Question =
    Question::about_everything(Program::AptMark, &["showmanual"]);

pub(crate) const RPM_PACKAGES: Question = Question::about_everything(
    Program::Rpm,
    &[
        "--query",
        "--all",
        "--queryformat",
        r"%{NAME}\t%{ARCH}\t%{VERSION}-%{RELEASE}\t%{LONGSIZE}\t%{VENDOR}\n",
    ],
);

pub(crate) const RPM_OWNERS: Question = Question {
    program: Program::Rpm,
    arguments: &[
        "--query",
        "--file",
        "--queryformat",
        r"[%{=NAME}\t%{=ARCH}\t%{FILENAMES}\n]",
    ],
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Any,
    longest_wait: LONGEST_WAIT,
};

pub(crate) const PACMAN_PACKAGES: Question =
    Question::about_everything(Program::Pacman, &["--query", "--info"]);

pub(crate) const PACMAN_OWNERS: Question = Question {
    program: Program::Pacman,
    arguments: &["--query", "--owns"],
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Any,
    longest_wait: LONGEST_WAIT,
};

pub(crate) const PACMAN_OWNER_OF_ONE_FILE: Question = Question {
    unowned_files: CodeWhenUnowned::None,
    ..PACMAN_OWNERS
};

pub(crate) const SNAPS: Question =
    Question::about_everything(Program::Snap, &["list", "--color=never", "--unicode=never"]);

pub(crate) const LAST_USE: Question = Question {
    program: Program::Mdls,
    arguments: &["-raw", "-name", "kMDItemLastUsedDate"],
    files: Files::One,
    unowned_files: CodeWhenUnowned::None,
    longest_wait: LONGEST_WAIT_FOR_ONE_BUNDLE,
};

pub(super) fn isolate_package_program(
    program: Program,
    command: &mut Command,
) -> Result<(), ProbeError> {
    let entry_of_root = (cfg!(unix) && is_elevated()).then(read_entry_of_root);
    let environment = choose_environment(&|name| env::var_os(name), entry_of_root.as_ref());
    let environment = environment.ok_or_else(|| {
        ProbeError::from_message(program, None, &OwnerError::NoEntryOfRoot.to_string())
    })?;
    environment.replace_that_of(command);
    Ok(())
}

pub(super) fn choose_environment(
    find_variable: &dyn Fn(&str) -> Option<OsString>,
    entry_of_root: Option<&Option<AccountEntry>>,
) -> Option<Environment> {
    if let Some(entry) = entry_of_root {
        let search_path = SystemPrograms::of_this_computer().write_search_path();
        return Environment::choose(RunBy::Root(entry.as_ref()), &[], search_path);
    }
    let kept = KEPT_VARIABLES.iter();
    let kept = kept.filter_map(|name| Some((*name, find_variable(name)?)));
    let kept: Vec<(&'static str, OsString)> = kept.collect();
    let search_path = find_variable("PATH").unwrap_or_default();
    Environment::choose(RunBy::ThePerson, &kept, search_path)
}
