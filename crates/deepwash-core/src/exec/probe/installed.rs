use std::env;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::Program;
use crate::platform::{is_elevated, read_account_home};

const END_OF_OPTIONS: &str = "--";
const MARKS_IN_A_PACKAGE: &[u8] = b"+-._:@";
const ENGLISH: &str = "C.UTF-8";
const KEPT_VARIABLES: [&str; 8] = [
    "DBUS_SESSION_BUS_ADDRESS",
    "HOME",
    "LOGNAME",
    "PATH",
    "TMPDIR",
    "USER",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
];
pub(super) const PATH_OF_ROOT: &str = "/usr/bin:/usr/sbin:/bin:/sbin";
const NAME_OF_ROOT: &str = "root";
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT_FOR_ONE_BUNDLE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Files {
    None,
    Many,
    One,
    Packages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodeWhenUnowned {
    None,
    Exactly(i32),
    Any,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Question {
    pub(super) program: Program,
    arguments: &'static [&'static str],
    files: Files,
    unowned_files: CodeWhenUnowned,
    pub(super) longest_wait: Duration,
}

impl Question {
    const fn about_everything(program: Program, arguments: &'static [&'static str]) -> Self {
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

pub(crate) const SNAPS: Question =
    Question::about_everything(Program::Snap, &["list", "--color=never", "--unicode=never"]);

pub(crate) const LAST_USE: Question = Question {
    program: Program::Mdls,
    arguments: &["-raw", "-name", "kMDItemLastUsedDate"],
    files: Files::One,
    unowned_files: CodeWhenUnowned::None,
    longest_wait: LONGEST_WAIT_FOR_ONE_BUNDLE,
};

pub(super) fn isolate_package_program(command: &mut Command) {
    let account_of_root = (cfg!(unix) && is_elevated()).then(|| read_account_home().ok().flatten());
    command.env_clear();
    command.envs(list_variables(&|name| env::var_os(name), account_of_root));
}

pub(super) fn list_variables(
    find_variable: &dyn Fn(&str) -> Option<OsString>,
    account_of_root: Option<Option<PathBuf>>,
) -> Vec<(&'static str, OsString)> {
    let mut variables = vec![("LC_ALL", ENGLISH.into())];
    let Some(home) = account_of_root else {
        let kept = KEPT_VARIABLES.iter();
        variables.extend(kept.filter_map(|name| Some((*name, find_variable(name)?))));
        return variables;
    };
    variables.extend([
        ("PATH", PATH_OF_ROOT.into()),
        ("USER", NAME_OF_ROOT.into()),
        ("LOGNAME", NAME_OF_ROOT.into()),
    ]);
    variables.extend(home.map(|home| ("HOME", home.into())));
    variables
}

pub(super) fn choose_search_path() -> OsString {
    if cfg!(unix) && is_elevated() {
        return PATH_OF_ROOT.into();
    }
    env::var_os("PATH").unwrap_or_default()
}
