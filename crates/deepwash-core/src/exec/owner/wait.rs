use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::OwnerError;
use super::at_work::AtWork;
use super::output::Output;
use crate::exec::probe::OWN_PROGRAMS;

const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(5);
const THREAD_OF_WHAT_GOES_ON: &str = "deepwash-command";

pub(super) struct Ended {
    pub status: ExitStatus,
    pub output: Option<String>,
    pub message: Option<String>,
}

pub(super) fn run_to_its_end(
    command: &mut Command,
    program: &str,
    limit: Duration,
    at_work: Option<AtWork>,
) -> Result<Ended, OwnerError> {
    let outputs = [Output::open(), Output::open()];
    run_with_outputs(command, program, limit, at_work, outputs)
}

pub(super) fn run_with_outputs(
    command: &mut Command,
    program: &str,
    limit: Duration,
    at_work: Option<AtWork>,
    [mut output, mut message]: [Output; 2],
) -> Result<Ended, OwnerError> {
    command
        .stdin(Stdio::null())
        .stdout(output.share())
        .stderr(message.share());
    let (child, own_program) = start(command).map_err(|error| OwnerError::NotStarted {
        program: program.to_string(),
        cause: error.to_string(),
    })?;
    let mut running = Running {
        child,
        outputs: [output, message],
        _at_work: at_work,
    };
    let beginning = Instant::now();
    loop {
        let ended = running.child.try_wait();
        let ended = ended.map_err(|error| OwnerError::Lost {
            program: program.to_string(),
            cause: error.to_string(),
        })?;
        if let Some(status) = ended {
            let [output, message] = &mut running.outputs;
            return Ok(Ended {
                status,
                output: output.read_the_end(),
                message: message.read_the_end(),
            });
        }
        if beginning.elapsed() >= limit {
            drop(own_program);
            running.go_on_in_the_background();
            return Err(OwnerError::TooSlow {
                program: program.to_string(),
                limit,
            });
        }
        running.forget_what_is_too_long();
        thread::sleep(PAUSE_BETWEEN_CHECKS);
    }
}

struct Running {
    child: Child,
    outputs: [Output; 2],
    _at_work: Option<AtWork>,
}

impl Running {
    fn forget_what_is_too_long(&self) {
        self.outputs
            .iter()
            .for_each(Output::forget_what_is_too_long);
    }

    fn go_on_in_the_background(mut self) {
        let watch = move || {
            while matches!(self.child.try_wait(), Ok(None)) {
                self.forget_what_is_too_long();
                thread::sleep(PAUSE_BETWEEN_CHECKS);
            }
        };
        let thread = thread::Builder::new().name(THREAD_OF_WHAT_GOES_ON.into());
        let _ = thread.spawn(watch);
    }
}

struct OwnProgram(u32);

impl Drop for OwnProgram {
    fn drop(&mut self) {
        OWN_PROGRAMS.forget(self.0);
    }
}

fn start(command: &mut Command) -> io::Result<(Child, OwnProgram)> {
    separate_from_the_terminal(command);
    let child = OWN_PROGRAMS.start(|| command.spawn(), Child::id)?;
    let own_program = OwnProgram(child.id());
    Ok((child, own_program))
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
