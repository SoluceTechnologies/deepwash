use std::env;
use std::ffi::OsStr;
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::ProbeError;
use super::arguments::find_risky_argument;
use super::docker::isolate_docker;
use super::find::{NotFound, Surroundings, find_program, resolve};
use super::git::isolate_git;
use super::installed::{Question, isolate_package_program};
use super::rpm_packages::has_packages_of_rpm;
use super::run::{Limits, run_within};
#[cfg(unix)]
use crate::exec::owner::SystemPrograms;
use crate::model::CancelToken;
#[cfg(unix)]
use crate::platform::is_elevated;
use crate::safety::Reach;
use crate::sanitize::clean_text;

#[cfg(unix)]
const OPEN_TO_OTHERS: &str = "other accounts can change it or a folder on its way, or it leads out of the folders of the system, so it is not started as root";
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
    Dnf,
    Zypper,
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
            Self::Dnf => "dnf5",
            Self::Zypper => "zypper",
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
    let file = find_file(program, folder)?;
    let limits = time_limits(time);
    start(program, (&file, folder), arguments, input, &limits, cancel)
}

pub(crate) fn ask(
    question: &Question,
    files: &[&OsStr],
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    ask_program_found_by(|program| find_file(program, None), question, files, cancel)
}

pub(crate) fn ask_in(
    search_path: &OsStr,
    question: &Question,
    files: &[&OsStr],
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let find = |program| find_in(search_path, program, None);
    ask_program_found_by(find, question, files, cancel)
}

fn ask_program_found_by(
    find: impl FnOnce(Program) -> Result<PathBuf, ProbeError>,
    question: &Question,
    files: &[&OsStr],
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let program = question.program;
    if let Some(file) = question.find_risky_file(files) {
        let argument = clean_text(file);
        return Err(ProbeError::NotReadOnly { program, argument });
    }
    if program == Program::Rpm && !has_packages_of_rpm(&Reach::of_this_run().root) {
        return Err(ProbeError::NotInstalled { program });
    }
    let limits = Limits {
        accepts_code: &|code| question.accepts(code),
        ..time_limits(question.longest_wait)
    };
    let arguments = question.write_arguments(files);
    let file = find(program)?;
    let input = Vec::new();
    start(program, (&file, None), &arguments, input, &limits, cancel)
}

fn time_limits(time: Duration) -> Limits<'static> {
    Limits {
        time,
        output_bytes: LARGEST_OUTPUT,
        accepts_code: &|_| false,
        answers_with_messages: false,
    }
}

fn start(
    program: Program,
    (file, folder): (&Path, Option<&Path>),
    arguments: &[&OsStr],
    input: Vec<u8>,
    limits: &Limits,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let mut command = prepare(program, file, arguments)?;
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    run_within(program, command, input, limits, cancel)
}

fn find_file(program: Program, folder: Option<&Path>) -> Result<PathBuf, ProbeError> {
    let usual = || env::var_os("PATH").unwrap_or_default();
    if matches!(program, Program::Git | Program::Docker) {
        return find_in(&usual(), program, folder);
    }
    let reach = Reach::of_this_run();
    if let Some(folders) = reach.find_folders_of_programs() {
        let file = find_in(&folders, program, folder)?;
        let is_inside = reach.holds(&resolve(&file));
        return is_inside
            .then_some(file)
            .ok_or(ProbeError::NotInstalled { program });
    }
    #[cfg(unix)]
    if is_elevated() {
        return find_for_root(program, &SystemPrograms::of_this_computer());
    }
    find_in(&usual(), program, folder)
}

#[cfg(unix)]
pub(in crate::exec) fn find_for_root(
    program: Program,
    system: &SystemPrograms,
) -> Result<PathBuf, ProbeError> {
    let name = program.file_name();
    system.find(name).ok_or_else(|| {
        if system.has(name) {
            ProbeError::from_message(program, None, OPEN_TO_OTHERS)
        } else {
            ProbeError::NotInstalled { program }
        }
    })
}

fn find_in(
    search_path: &OsStr,
    program: Program,
    folder: Option<&Path>,
) -> Result<PathBuf, ProbeError> {
    let surroundings = Surroundings::new(folder, env::current_dir().ok().as_deref());
    find_program(program.file_name(), search_path, &surroundings).map_err(|problem| match problem {
        NotFound::Nowhere => ProbeError::NotInstalled { program },
        NotFound::OnlyAt(place) => ProbeError::InThisFolder {
            program,
            place: clean_text(place.as_os_str()),
        },
    })
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program of the table of owner commands, for the question of its row"
)]
pub(in crate::exec) fn start_question(
    program: Program,
    file: &Path,
    (time, answers_by_failing): (Duration, bool),
    cancel: &CancelToken,
    prepare: impl FnOnce(&mut Command),
) -> Result<Vec<u8>, ProbeError> {
    let mut command = Command::new(file);
    prepare(&mut command);
    let limits = Limits {
        accepts_code: &|_| answers_by_failing,
        answers_with_messages: answers_by_failing,
        ..time_limits(time)
    };
    run_within(program, command, Vec::new(), &limits, cancel)
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program found by its full path, for a question that changes nothing"
)]
fn prepare(program: Program, file: &Path, arguments: &[&OsStr]) -> Result<Command, ProbeError> {
    let mut command = Command::new(file);
    match program {
        Program::Git => isolate_git(&mut command, arguments),
        Program::Docker => isolate_docker(&mut command),
        _ => isolate_package_program(program, &mut command)?,
    }
    command.args(arguments);
    Ok(command)
}
