use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::OwnerError;
use super::output::Output;
use crate::exec::probe::OWN_PROGRAMS;

const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(5);

pub(super) struct Ended {
    pub status: ExitStatus,
    pub output: String,
    pub message: String,
}

pub(super) fn run_to_its_end(
    command: &mut Command,
    program: &str,
    limit: Duration,
) -> Result<Ended, OwnerError> {
    let program = program.to_string();
    let fail = |error: io::Error| OwnerError::NotStarted {
        program: program.clone(),
        cause: error.to_string(),
    };
    let output = Output::open().map_err(fail)?;
    let message = Output::open().map_err(fail)?;
    command
        .stdin(Stdio::null())
        .stdout(output.share().map_err(fail)?)
        .stderr(message.share().map_err(fail)?);
    let mut started = Started::start(command).map_err(fail)?;
    let beginning = Instant::now();
    loop {
        let ended = started.child.try_wait();
        let ended = ended.map_err(|error| OwnerError::Lost {
            program: program.clone(),
            cause: error.to_string(),
        })?;
        if let Some(status) = ended {
            return Ok(Ended {
                status,
                output: output.read_the_end(),
                message: message.read_the_end(),
            });
        }
        if beginning.elapsed() >= limit {
            return Err(OwnerError::TooSlow { program, limit });
        }
        output.forget_what_is_too_long();
        message.forget_what_is_too_long();
        thread::sleep(PAUSE_BETWEEN_CHECKS);
    }
}

struct Started {
    child: Child,
}

impl Started {
    fn start(command: &mut Command) -> io::Result<Self> {
        separate_from_the_terminal(command);
        let child = OWN_PROGRAMS.start(|| command.spawn(), Child::id)?;
        Ok(Self { child })
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        OWN_PROGRAMS.forget(self.child.id());
    }
}

#[cfg(unix)]
fn separate_from_the_terminal(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}

#[cfg(windows)]
fn separate_from_the_terminal(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};

    command.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | CREATE_NO_WINDOW.0);
}
