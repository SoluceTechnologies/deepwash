use std::env;
use std::ffi::OsStr;
use std::fmt::{self, Display, Formatter};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::ProbeError;
use super::arguments::find_risky_argument;
use super::docker::isolate_docker;
use super::find::{Surroundings, find_program};
use super::git::isolate_git;
use super::run::{Limits, run_within};
use crate::model::CancelToken;

const LARGEST_OUTPUT: u64 = 64_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Git,
    Docker,
    Snap,
    Paccache,
}

impl Program {
    fn file_name(self) -> &'static str {
        match self {
            Self::Git if cfg!(windows) => "git.exe",
            Self::Git => "git",
            Self::Docker if cfg!(windows) => "docker.exe",
            Self::Docker => "docker",
            Self::Snap => "snap",
            Self::Paccache => "paccache",
        }
    }
}

impl Display for Program {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::Git => "git",
            Self::Docker => "docker",
            Self::Snap => "snap",
            Self::Paccache => "paccache",
        })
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
    let surroundings = Surroundings::new(folder, env::current_dir().ok().as_deref());
    let search_path = env::var_os("PATH").unwrap_or_default();
    let file = find_program(program.file_name(), &search_path, &surroundings)
        .ok_or(ProbeError::NotInstalled { program })?;
    let mut command = prepare(program, &file, arguments);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let limits = Limits {
        time,
        output_bytes: LARGEST_OUTPUT,
    };
    run_within(program, command, input, &limits, cancel)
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
    let limits = Limits {
        time,
        output_bytes: LARGEST_OUTPUT,
    };
    run_within(program, command, Vec::new(), &limits, cancel)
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
        Program::Snap | Program::Paccache => {}
    }
    command.args(arguments);
    command
}
