use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Display, Formatter};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::ProbeError;
use super::arguments::find_risky_argument;
use super::docker::isolate_docker;
use super::find::{NotFound, Surroundings, find_program};
use super::git::isolate_git;
use super::installed::{Question, isolate_package_program};
use super::run::{Limits, run_within};
use crate::model::CancelToken;
use crate::sanitize::clean_text;

const LARGEST_OUTPUT: u64 = 64_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Git,
    Docker,
    DpkgQuery,
    AptMark,
    Rpm,
    Pacman,
    Snap,
    Mdls,
    AptGet,
    Systemctl,
    Plutil,
    Wevtutil,
    Paccache,
    Curl,
}

impl Program {
    fn file_name(self) -> &'static str {
        match self {
            Self::Git if cfg!(windows) => "git.exe",
            Self::Git => "git",
            Self::Docker if cfg!(windows) => "docker.exe",
            Self::Docker => "docker",
            Self::DpkgQuery => "dpkg-query",
            Self::AptMark => "apt-mark",
            Self::Rpm => "rpm",
            Self::Pacman => "pacman",
            Self::Snap => "snap",
            Self::Mdls => "mdls",
            Self::AptGet => "apt-get",
            Self::Systemctl => "systemctl",
            Self::Plutil => "plutil",
            Self::Wevtutil => "wevtutil.exe",
            Self::Paccache => "paccache",
            Self::Curl => "curl",
        }
    }
}

impl Display for Program {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str(self.file_name().trim_end_matches(".exe"))
    }
}

pub fn probe(
    program: Program,
    arguments: &[&OsStr],
    folder: Option<&Path>,
    time: Duration,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    probe_with_input(program, arguments, folder, time, cancel, Vec::new())
}

pub fn probe_with_input(
    program: Program,
    arguments: &[&OsStr],
    folder: Option<&Path>,
    time: Duration,
    cancel: &CancelToken,
    input: Vec<u8>,
) -> Result<Vec<u8>, ProbeError> {
    if let Some(argument) = find_risky_argument(program, arguments) {
        return Err(ProbeError::NotReadOnly { program, argument });
    }
    start(
        program,
        arguments,
        (folder, &read_search_path()),
        input,
        &time_limits(time),
        cancel,
    )
}

pub(crate) fn ask(
    question: &Question,
    files: &[&OsStr],
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    ask_in(&read_search_path(), question, files, cancel)
}

pub(crate) fn ask_in(
    search_path: &OsStr,
    question: &Question,
    files: &[&OsStr],
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let program = question.program;
    if let Some(file) = question.find_risky_file(files) {
        let argument = clean_text(file);
        return Err(ProbeError::NotReadOnly { program, argument });
    }
    let limits = Limits {
        accepts_code: &|code| question.accepts(code),
        ..time_limits(question.longest_wait)
    };
    let arguments = question.write_arguments(files);
    start(
        program,
        &arguments,
        (None, search_path),
        Vec::new(),
        &limits,
        cancel,
    )
}

fn read_search_path() -> OsString {
    env::var_os("PATH").unwrap_or_default()
}

fn time_limits(time: Duration) -> Limits<'static> {
    Limits {
        time,
        output_bytes: LARGEST_OUTPUT,
        accepts_code: &|_| false,
    }
}

fn start(
    program: Program,
    arguments: &[&OsStr],
    (folder, search_path): (Option<&Path>, &OsStr),
    input: Vec<u8>,
    limits: &Limits,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let surroundings = Surroundings::new(folder, env::current_dir().ok().as_deref());
    let file =
        find_program(program.file_name(), search_path, &surroundings).map_err(|problem| {
            match problem {
                NotFound::Nowhere => ProbeError::NotInstalled { program },
                NotFound::OnlyAt(place) => ProbeError::InThisFolder {
                    program,
                    place: clean_text(place.as_os_str()),
                },
            }
        })?;
    let mut command = prepare(program, &file, arguments);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    run_within(program, command, input, limits, cancel)
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program of the table of owner commands, for the question of its row"
)]
pub(in crate::exec) fn start_question(
    program: Program,
    file: &Path,
    time: Duration,
    cancel: &CancelToken,
    prepare: impl FnOnce(&mut Command),
) -> Result<Vec<u8>, ProbeError> {
    let mut command = Command::new(file);
    prepare(&mut command);
    run_within(program, command, Vec::new(), &time_limits(time), cancel)
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program found by its full path, for a question that changes nothing"
)]
fn prepare(program: Program, file: &Path, arguments: &[&OsStr]) -> Command {
    let mut command = Command::new(file);
    match program {
        Program::Git => isolate_git(&mut command, arguments),
        Program::Docker => isolate_docker(&mut command),
        _ => isolate_package_program(&mut command),
    }
    command.args(arguments);
    command
}
