use std::ffi::OsStr;
use std::process::Command;

use super::Program;

const END_OF_OPTIONS: &str = "--";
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
const BREW_SETTINGS: [&str; 4] = [
    "HOMEBREW_NO_ANALYTICS",
    "HOMEBREW_NO_AUTO_UPDATE",
    "HOMEBREW_NO_COLOR",
    "HOMEBREW_NO_ENV_HINTS",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Files {
    None,
    Many,
    One,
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
}

impl Question {
    const fn about_everything(program: Program, arguments: &'static [&'static str]) -> Self {
        Self {
            program,
            arguments,
            files: Files::None,
            unowned_files: CodeWhenUnowned::None,
        }
    }

    pub(super) fn write_arguments<'a>(&self, files: &[&'a OsStr]) -> Vec<&'a OsStr> {
        let end_of_options = (self.files == Files::Many).then_some(END_OF_OPTIONS);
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
            Files::Many => !files.is_empty(),
            Files::One => files.len() == 1,
        };
        if !has_usual_count {
            return Some(OsStr::new("another number of files"));
        }
        files.iter().find(|file| !is_plain_path(file)).copied()
    }
}

fn is_plain_path(file: &OsStr) -> bool {
    let has_control_character = file.as_encoded_bytes().iter().any(u8::is_ascii_control);
    file.as_encoded_bytes().starts_with(b"/") && !has_control_character
}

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
};

pub(crate) const DEBIAN_PACKAGES_CHOSEN_BY_HAND: Question =
    Question::about_everything(Program::AptMark, &["showmanual"]);

pub(crate) const RPM_PACKAGES: Question = Question::about_everything(
    Program::Rpm,
    &[
        "--query",
        "--all",
        "--queryformat",
        r"%{NAME}\t%{VERSION}-%{RELEASE}\t%{LONGSIZE}\t%{VENDOR}\n",
    ],
);

pub(crate) const RPM_OWNERS: Question = Question {
    program: Program::Rpm,
    arguments: &[
        "--query",
        "--file",
        "--queryformat",
        r"[%{=NAME}\t%{FILENAMES}\n]",
    ],
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Any,
};

pub(crate) const PACMAN_PACKAGES: Question =
    Question::about_everything(Program::Pacman, &["--query", "--info"]);

pub(crate) const PACMAN_OWNERS: Question = Question {
    program: Program::Pacman,
    arguments: &["--query", "--owns"],
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Exactly(1),
};

pub(crate) const SNAPS: Question =
    Question::about_everything(Program::Snap, &["list", "--color=never", "--unicode=never"]);

pub(crate) const FLATPAKS: Question = Question::about_everything(
    Program::Flatpak,
    &[
        "list",
        "--app",
        "--columns=application,name,version,origin,installation,size,ref",
    ],
);

pub(crate) const CASKS: Question =
    Question::about_everything(Program::Brew, &["list", "--cask", "--versions"]);

pub(crate) const LAST_USE: Question = Question {
    program: Program::Mdls,
    arguments: &["-raw", "-name", "kMDItemLastUsedDate"],
    files: Files::One,
    unowned_files: CodeWhenUnowned::None,
};

pub(super) fn isolate_package_program(command: &mut Command, program: Program) {
    command.env_clear();
    for name in KEPT_VARIABLES {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.env("LC_ALL", ENGLISH);
    if program == Program::Brew {
        command.envs(BREW_SETTINGS.map(|name| (name, "1")));
    }
}
