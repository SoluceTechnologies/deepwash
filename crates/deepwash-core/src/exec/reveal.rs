use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::probe::is_executable;
use crate::platform::{VariableLookup, is_elevated_by_sudo, is_root_user};
use crate::safety::System;

const TIME_FOR_A_REFUSAL: Duration = Duration::from_secs(2);
const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(20);
const OPENER: &str = "xdg-open";
const SYSTEM_FOLDERS: [&str; 3] = ["/usr/bin", "/bin", "/run/current-system/sw/bin"];
const MARKS_OF_A_DISTANT_TERMINAL: [&str; 3] = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"];

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum RevealError {
    #[error(
        "the file manager is not opened from here: this terminal is on another computer, runs as the administrator, or has no display"
    )]
    NoDisplay,
    #[error("no file manager was found. Deepwash looked for {}", .wanted.display())]
    NotInstalled { wanted: PathBuf },
    #[error("the file manager needs a full path that can be read as one")]
    UnusablePath,
    #[error("the file manager could not be opened: {source}")]
    NotStarted { source: io::Error },
    #[error("the file manager did not accept the folder: {status}")]
    Refused { status: ExitStatus },
}

#[derive(Debug, PartialEq, Eq)]
struct Start {
    program: PathBuf,
    arguments: Vec<OsString>,
}

pub fn can_reveal() -> bool {
    let is_administrator = is_root_user() || is_elevated_by_sudo();
    !is_administrator && has_a_display(System::CURRENT, &|name| env::var_os(name))
}

pub fn reveal(path: &Path) -> Result<(), RevealError> {
    if !can_reveal() {
        return Err(RevealError::NoDisplay);
    }
    let start = prepare(System::CURRENT, path, &|name| env::var_os(name))?;
    let status = launch(&start)?;
    let is_told_by_the_status = System::CURRENT != System::Windows;
    match status {
        Some(status) if is_told_by_the_status && !status.success() => {
            Err(RevealError::Refused { status })
        }
        _ => Ok(()),
    }
}

fn has_a_display(system: System, variables: VariableLookup) -> bool {
    let is_set = |name: &str| variables(name).is_some_and(|value| !value.is_empty());
    if MARKS_OF_A_DISTANT_TERMINAL.into_iter().any(is_set) {
        return false;
    }
    match system {
        System::Linux => is_set("WAYLAND_DISPLAY") || is_set("DISPLAY"),
        System::MacOs | System::Windows => true,
    }
}

fn prepare(system: System, path: &Path, variables: VariableLookup) -> Result<Start, RevealError> {
    if !path.is_absolute() {
        return Err(RevealError::UnusablePath);
    }
    match system {
        System::Linux => Ok(Start {
            program: find_opener(&SYSTEM_FOLDERS.map(Path::new))?,
            arguments: vec![path.parent().unwrap_or(path).into()],
        }),
        System::MacOs => Ok(Start {
            program: "/usr/bin/open".into(),
            arguments: vec!["-R".into(), path.into()],
        }),
        System::Windows => {
            let folder = variables("SystemRoot").map(PathBuf::from);
            let folder = folder.filter(|folder| folder.is_absolute());
            let mut argument = OsString::from("/select,\"");
            argument.push(path);
            argument.push("\"");
            Ok(Start {
                program: folder
                    .unwrap_or_else(|| r"C:\Windows".into())
                    .join("explorer.exe"),
                arguments: vec![argument],
            })
        }
    }
}

fn find_opener(folders: &[&Path]) -> Result<PathBuf, RevealError> {
    let mut programs = folders.iter().map(|folder| folder.join(OPENER));
    let found = programs.find(|program| is_executable(program));
    found.ok_or(RevealError::NotInstalled {
        wanted: OPENER.into(),
    })
}

fn launch(start: &Start) -> Result<Option<ExitStatus>, RevealError> {
    if !is_executable(&start.program) {
        let wanted = start.program.clone();
        return Err(RevealError::NotInstalled { wanted });
    }
    let fail = |source| RevealError::NotStarted { source };
    let mut child = build_command(start).spawn().map_err(fail)?;
    let started = Instant::now();
    while started.elapsed() < TIME_FOR_A_REFUSAL {
        if let Some(status) = child.try_wait().map_err(fail)? {
            return Ok(Some(status));
        }
        thread::sleep(PAUSE_BETWEEN_LOOKS);
    }
    let _ = thread::Builder::new().spawn(move || child.wait());
    Ok(None)
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts the file manager of the system by its full path, without a shell"
)]
fn build_command(start: &Start) -> Command {
    let mut command = Command::new(&start.program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("BROWSER");
    if let Some(folder) = start.program.parent() {
        command.current_dir(folder);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command
            .args(&start.arguments)
            .env("PATH", SYSTEM_FOLDERS.join(":"))
            .process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for argument in &start.arguments {
            command.raw_arg(argument);
        }
    }
    command
}

#[cfg(test)]
mod tests;
