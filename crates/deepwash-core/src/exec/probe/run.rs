use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::own_programs::OWN_PROGRAMS;
use super::{ProbeError, Program};
use crate::model::CancelToken;
#[cfg(windows)]
use crate::platform::Job;

const LONGEST_MESSAGE: u64 = 2_000;
const LONGEST_END: Duration = Duration::from_secs(1);
const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(1);
const LONGEST_WAIT_BEFORE_CANCELLING: Duration = Duration::from_millis(20);

pub(super) struct Limits<'a> {
    pub time: Duration,
    pub output_bytes: u64,
    pub accepts_code: &'a (dyn Fn(i32) -> bool + Sync),
    pub answers_with_messages: bool,
}

pub(super) fn run_within(
    program: Program,
    mut command: Command,
    input: Vec<u8>,
    limits: &Limits,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    let fail = |error: io::Error| ProbeError::from_message(program, None, &error.to_string());
    let patience = Patience {
        program,
        started: Instant::now(),
        limit: limits.time,
        cancel,
    };

    let mut running = RunningProgram::start(&mut command, !input.is_empty()).map_err(fail)?;
    write_in_background(running.child.stdin.take(), input);
    let (output, messages) = (running.child.stdout.take(), running.child.stderr.take());
    let most = limits.output_bytes + 1;
    let (output, message) = if limits.answers_with_messages {
        (
            read_in_background(messages, most),
            read_in_background(output, LONGEST_MESSAGE),
        )
    } else {
        (
            read_in_background(output, most),
            read_in_background(messages, LONGEST_MESSAGE),
        )
    };

    let output = patience.receive(&output)?.map_err(fail)?;
    if output.len() as u64 > limits.output_bytes {
        return Err(ProbeError::OutputTooLarge {
            program,
            limit: limits.output_bytes,
        });
    }
    let status = loop {
        if let Some(status) = running.find_end().map_err(fail)? {
            break status;
        }
        patience.check()?;
        thread::sleep(PAUSE_BETWEEN_CHECKS);
    };
    if status.success() || status.code().is_some_and(limits.accepts_code) {
        return Ok(output);
    }
    let message = patience.receive(&message).ok().and_then(Result::ok);
    Err(ProbeError::from_message(
        program,
        status.code(),
        &String::from_utf8_lossy(&message.unwrap_or_default()),
    ))
}

struct Patience<'a> {
    program: Program,
    started: Instant,
    limit: Duration,
    cancel: &'a CancelToken,
}

impl Patience<'_> {
    fn check(&self) -> Result<Duration, ProbeError> {
        let program = self.program;
        if self.cancel.is_cancelled() {
            return Err(ProbeError::Cancelled { program });
        }
        let limit = self.limit;
        match limit.saturating_sub(self.started.elapsed()) {
            Duration::ZERO => Err(ProbeError::TooSlow { program, limit }),
            remaining => Ok(remaining),
        }
    }

    fn receive(
        &self,
        stream: &Receiver<io::Result<Vec<u8>>>,
    ) -> Result<io::Result<Vec<u8>>, ProbeError> {
        loop {
            let wait = self.check()?.min(LONGEST_WAIT_BEFORE_CANCELLING);
            match stream.recv_timeout(wait) {
                Ok(content) => return Ok(content),
                Err(RecvTimeoutError::Disconnected) => return Ok(Ok(Vec::new())),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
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
        let child = OWN_PROGRAMS.start(
            || std::os::unix::process::CommandExt::process_group(command, 0).spawn(),
            Child::id,
        )?;
        #[cfg(windows)]
        let (child, job) = OWN_PROGRAMS.start(|| Job::start(command), |(child, _)| child.id())?;
        Ok(Self {
            child,
            #[cfg(windows)]
            job,
            has_ended: false,
        })
    }

    fn find_end(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        self.has_ended = status.is_some();
        Ok(status)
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
        while self.find_end()?.is_none() && stopped.elapsed() < LONGEST_END {
            thread::sleep(PAUSE_BETWEEN_CHECKS);
        }
        Ok(())
    }
}

impl Drop for RunningProgram {
    fn drop(&mut self) {
        if !self.has_ended {
            let _ = self.stop();
        }
        OWN_PROGRAMS.forget(self.child.id());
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
