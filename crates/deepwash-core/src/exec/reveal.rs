use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::probe::is_executable;
#[cfg(windows)]
use crate::platform::find_windows_folder;
use crate::platform::{Kind, VariableLookup, has_administrator_rights, metadata};
use crate::safety::System;
use crate::sanitize::clean_text;

const TIME_FOR_A_REFUSAL: Duration = Duration::from_secs(2);
const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(20);
const SYSTEM_FOLDERS: [&str; 3] = ["/usr/bin", "/bin", "/run/current-system/sw/bin"];
const MARKS_OF_A_DISTANT_TERMINAL: [&str; 3] = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"];

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum RevealError {
    #[error(
        "the file manager is not opened from here: this terminal is on another computer, runs as the administrator, or has no display"
    )]
    NoDisplay,
    #[error(
        "no file manager was found. Deepwash looked for '{wanted}' in the folders of the system"
    )]
    NotInstalled { wanted: &'static str },
    #[error("'{}' is no folder any more, so nothing was opened", clean_text(.folder.as_os_str()))]
    NotAFolder { folder: PathBuf },
    #[error("the file manager needs a full path that can be read as one")]
    UnusablePath,
    #[error("the file manager could not be opened: {source}")]
    NotStarted { source: io::Error },
    #[error("the file manager did not accept the folder: {status}")]
    Refused { status: ExitStatus },
}

struct Start {
    program: PathBuf,
    arguments: Vec<OsString>,
}

pub fn can_reveal() -> bool {
    !has_administrator_rights() && has_a_display(System::CURRENT, &|name| env::var_os(name))
}

pub fn reveal(path: &Path) -> Result<(), RevealError> {
    if !can_reveal() {
        return Err(RevealError::NoDisplay);
    }
    let start = Start {
        arguments: list_arguments(System::CURRENT, path)?,
        program: find_program(System::CURRENT, find_windows_folder(), &SYSTEM_FOLDERS)?,
    };
    check_folder_around(path)?;
    let status = launch(&start, TIME_FOR_A_REFUSAL)?;
    let is_told_by_the_status = System::CURRENT != System::Windows;
    match status {
        Some(status) if is_told_by_the_status && !status.success() => {
            Err(RevealError::Refused { status })
        }
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn find_windows_folder() -> Option<PathBuf> {
    None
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

fn list_arguments(system: System, path: &Path) -> Result<Vec<OsString>, RevealError> {
    if !path.is_absolute() {
        return Err(RevealError::UnusablePath);
    }
    Ok(match system {
        System::Linux => vec![find_folder_around(path).into()],
        System::MacOs => vec!["-R".into(), path.into()],
        System::Windows => {
            let mut argument = OsString::from("/select,\"");
            argument.push(path);
            argument.push("\"");
            vec![argument]
        }
    })
}

fn find_folder_around(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

fn check_folder_around(path: &Path) -> Result<(), RevealError> {
    let folder = find_folder_around(path);
    match metadata(folder) {
        Ok(found) if found.kind == Kind::Dir => Ok(()),
        _ => Err(RevealError::NotAFolder {
            folder: folder.to_path_buf(),
        }),
    }
}

fn find_program(
    system: System,
    windows_folder: Option<PathBuf>,
    system_folders: &[&str],
) -> Result<PathBuf, RevealError> {
    let (wanted, places): (&str, Vec<PathBuf>) = match system {
        System::Linux => (
            "xdg-open",
            system_folders.iter().map(PathBuf::from).collect(),
        ),
        System::MacOs => ("open", vec!["/usr/bin".into()]),
        System::Windows => ("explorer.exe", windows_folder.into_iter().collect()),
    };
    let mut programs = places.into_iter().map(|folder| folder.join(wanted));
    let found = programs.find(|program| is_executable(program));
    found.ok_or(RevealError::NotInstalled { wanted })
}

fn launch(start: &Start, time_for_a_refusal: Duration) -> Result<Option<ExitStatus>, RevealError> {
    let fail = |source| RevealError::NotStarted { source };
    let mut child = build_command(start).spawn().map_err(fail)?;
    let started = Instant::now();
    while started.elapsed() < time_for_a_refusal {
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
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace a folder and start programs inside their own temporary folder"
)]
mod tests;
