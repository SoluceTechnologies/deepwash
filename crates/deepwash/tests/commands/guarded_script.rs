use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::MadeUpHome;

const LONGEST_LIFE_IN_SECONDS: u32 = 180;
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(10);

pub struct Settings<'a> {
    pub size: (usize, usize),
    pub variables: &'a [(&'a str, &'a str)],
    pub is_in_sandbox: bool,
    pub longest_life_in_seconds: u32,
}

impl Default for Settings<'_> {
    fn default() -> Self {
        Self {
            size: (100, 30),
            variables: &[],
            is_in_sandbox: true,
            longest_life_in_seconds: LONGEST_LIFE_IN_SECONDS,
        }
    }
}

pub struct GuardedScript {
    pub program: Child,
    pub pid_file: PathBuf,
    group_file: PathBuf,
    has_ended: bool,
}

pub struct Answered {
    pub code: i32,
    pub text: String,
}

impl GuardedScript {
    #[allow(
        clippy::disallowed_methods,
        reason = "the test runs the program inside a terminal made by another one"
    )]
    pub fn start(home: &MadeUpHome, command: &str, settings: &Settings) -> Option<Self> {
        static STARTED_COUNT: AtomicU32 = AtomicU32::new(0);
        let number = STARTED_COUNT.fetch_add(1, Ordering::Relaxed);
        let group_file = home.sandbox.join(format!("group-{number}"));
        let pid_file = home.sandbox.join(format!("pid-{number}"));
        let longest_life = settings.longest_life_in_seconds;
        let script = format!(
            "echo $$ > \"$GROUP_FILE\"; \
             (sleep {longest_life}; kill -s KILL -- -$$) </dev/null >/dev/null 2>&1 & \
             {command}"
        );
        let mut terminal = Command::new("script");
        if cfg!(target_os = "macos") {
            terminal.args(["-q", "/dev/null", "/bin/sh", "-c", &script]);
        } else {
            terminal.args(["-qec", &script, "/dev/null"]);
        }
        terminal
            .envs(home.list_variables())
            .env("DEEPWASH", env!("CARGO_BIN_EXE_deepwash"))
            .env("PID_FILE", &pid_file)
            .env("GROUP_FILE", &group_file)
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm-256color")
            .env("LC_ALL", "C.UTF-8")
            .envs(settings.variables.iter().copied())
            .env_remove("NO_COLOR")
            .env_remove("SUDO_UID");
        if !settings.is_in_sandbox {
            terminal.env_remove("DEEPWASH_SANDBOX");
        }
        let program = terminal
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        Some(Self {
            program,
            pid_file,
            group_file,
            has_ended: false,
        })
    }

    pub fn wait_for_the_end(&mut self) -> Option<i32> {
        let started = Instant::now();
        while started.elapsed() < LONGEST_WAIT {
            if let Some(status) = self.program.try_wait().unwrap() {
                self.has_ended = true;
                return status.code();
            }
            thread::sleep(PAUSE);
        }
        None
    }

    #[cfg(target_os = "linux")]
    pub fn answer(
        mut self,
        typed_early: &str,
        is_asked: impl Fn(&[u8]) -> bool,
        answer: &str,
    ) -> Answered {
        let mut keyboard = self.program.stdin.take().unwrap();
        keyboard.write_all(typed_early.as_bytes()).unwrap();
        let mut output = self.program.stdout.take().unwrap();
        let (mut text, mut byte, mut is_answered) = (Vec::new(), [0], false);
        while output.read(&mut byte).unwrap() > 0 {
            text.push(byte[0]);
            if !is_answered && is_asked(&text) {
                keyboard.write_all(answer.as_bytes()).unwrap();
                is_answered = true;
            }
        }
        Answered {
            code: self.wait_for_the_end().unwrap(),
            text: String::from_utf8_lossy(&text).into_owned(),
        }
    }
}

impl Drop for GuardedScript {
    fn drop(&mut self) {
        if self.has_ended {
            return;
        }
        if let Ok(group) = fs::read_to_string(&self.group_file) {
            send_signal("KILL", &format!("-{}", group.trim()));
        }
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test sends signals to the programs that it started"
)]
pub fn send_signal(signal: &str, number: &str) -> bool {
    let sent = Command::new("kill")
        .args(["-s", signal, "--", number])
        .stderr(Stdio::null())
        .status();
    sent.is_ok_and(|status| status.success())
}

pub fn wait_until_gone(number: &str) {
    let started = Instant::now();
    while send_signal("0", number) {
        assert!(
            started.elapsed() < LONGEST_WAIT,
            "the program is still there"
        );
        thread::sleep(PAUSE);
    }
}
