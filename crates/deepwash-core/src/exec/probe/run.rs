use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::{ProbeError, Program};
#[cfg(windows)]
use crate::platform::Job;

const LONGEST_MESSAGE: u64 = 2_000;
const LONGEST_END: Duration = Duration::from_secs(1);
const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(1);

pub(super) struct Limits {
    pub time: Duration,
    pub output_bytes: u64,
}

pub(super) fn run_within(
    program: Program,
    mut command: Command,
    input: Vec<u8>,
    limits: &Limits,
) -> Result<Vec<u8>, ProbeError> {
    let started = Instant::now();
    let remaining_time = || limits.time.saturating_sub(started.elapsed());
    let too_slow = || ProbeError::TooSlow {
        program,
        limit: limits.time,
    };
    let fail = |error: io::Error| ProbeError::from_message(program, None, &error.to_string());

    let mut running = RunningProgram::start(&mut command, !input.is_empty()).map_err(fail)?;
    write_in_background(running.child.stdin.take(), input);
    let output = read_in_background(running.child.stdout.take(), limits.output_bytes + 1);
    let message = read_in_background(running.child.stderr.take(), LONGEST_MESSAGE);

    let output = match output.recv_timeout(remaining_time()) {
        Ok(output) => output.map_err(fail)?,
        Err(RecvTimeoutError::Timeout) => return Err(too_slow()),
        Err(RecvTimeoutError::Disconnected) => Vec::new(),
    };
    if output.len() as u64 > limits.output_bytes {
        return Err(ProbeError::OutputTooLarge {
            program,
            limit: limits.output_bytes,
        });
    }
    let status = running
        .wait_for_end(remaining_time)
        .map_err(fail)?
        .ok_or_else(too_slow)?;
    if status.success() {
        return Ok(output);
    }
    let message = message.recv_timeout(remaining_time());
    let message = message.ok().and_then(Result::ok).unwrap_or_default();
    Err(ProbeError::from_message(
        program,
        status.code(),
        &String::from_utf8_lossy(&message),
    ))
}

struct RunningProgram {
    child: Child,
    #[cfg(windows)]
    job: Job,
    has_ended: bool,
}

impl RunningProgram {
    fn start(command: &mut Command, has_input: bool) -> io::Result<Self> {
        let input = if has_input {
            Stdio::piped()
        } else {
            Stdio::null()
        };
        command
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        let child = std::os::unix::process::CommandExt::process_group(command, 0).spawn()?;
        #[cfg(windows)]
        let (child, job) = Job::start(command)?;
        Ok(Self {
            child,
            #[cfg(windows)]
            job,
            has_ended: false,
        })
    }

    fn wait_for_end(
        &mut self,
        remaining_time: impl Fn() -> Duration,
    ) -> io::Result<Option<ExitStatus>> {
        loop {
            if let Some(status) = self.child.try_wait()? {
                self.has_ended = true;
                return Ok(Some(status));
            }
            if remaining_time().is_zero() {
                return Ok(None);
            }
            thread::sleep(PAUSE_BETWEEN_CHECKS);
        }
    }

    fn stop(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        {
            use rustix::process::{Pid, Signal, kill_process_group};
            kill_process_group(Pid::from_child(&self.child), Signal::KILL)?;
        }
        #[cfg(windows)]
        self.job.stop()?;
        let stopped = Instant::now();
        self.wait_for_end(|| LONGEST_END.saturating_sub(stopped.elapsed()))
            .map(drop)
    }
}

impl Drop for RunningProgram {
    fn drop(&mut self) {
        if !self.has_ended {
            let _ = self.stop();
        }
    }
}

fn write_in_background(stream: Option<ChildStdin>, input: Vec<u8>) {
    if let Some(mut stream) = stream {
        thread::spawn(move || {
            let _ = stream.write_all(&input);
        });
    }
}

fn read_in_background(
    stream: Option<impl Read + Send + 'static>,
    limit: u64,
) -> Receiver<io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    if let Some(mut stream) = stream {
        thread::spawn(move || {
            let mut content = Vec::new();
            let outcome = stream.by_ref().take(limit).read_to_end(&mut content);
            let _ = sender.send(outcome.map(|_| content));
            let _ = io::copy(&mut stream, &mut io::sink());
        });
    }
    receiver
}
