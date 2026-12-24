use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::screen::{HEIGHT, Screen, WIDTH};
use crate::support::{MadeUpHome, report_not_run};

const DEADLINE: Duration = Duration::from_secs(30);
pub const PURGE_THAT_TELLS_ITS_NUMBER: &str =
    "sh -c 'echo $$ > \"$PID_FILE\"; exec \"$DEEPWASH\" purge'";
const LONGEST_LIFE_IN_SECONDS: u32 = 180;
const PAUSE: Duration = Duration::from_millis(10);
const LONG_ENOUGH_TO_READ: Duration = Duration::from_millis(1_300);
const ENTERS_THE_SCREEN: &str = "\u{1b}[?1049h";
const LEAVES_THE_SCREEN: &str = "\u{1b}[?1049l";

pub struct LiveTerminal {
    program: Child,
    keyboard: ChildStdin,
    pid_file: PathBuf,
    group_file: PathBuf,
    has_ended: bool,
    written: Arc<Mutex<Vec<u8>>>,
}

pub struct Ended {
    pub code: i32,
    pub text: String,
}

pub struct Settings<'a> {
    pub size: (usize, usize),
    pub variables: &'a [(&'a str, &'a str)],
    pub is_in_sandbox: bool,
    pub longest_life_in_seconds: u32,
}

impl Default for Settings<'_> {
    fn default() -> Self {
        Self {
            size: (WIDTH, HEIGHT),
            variables: &[],
            is_in_sandbox: true,
            longest_life_in_seconds: LONGEST_LIFE_IN_SECONDS,
        }
    }
}

fn locate_pid_file(home: &MadeUpHome) -> PathBuf {
    home.sandbox.join("pid")
}

fn locate_group_file(home: &MadeUpHome) -> PathBuf {
    home.sandbox.join("group")
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program inside a terminal made by another one"
)]
fn start(home: &MadeUpHome, script: &str, settings: &Settings) -> Option<Child> {
    let mut terminal = Command::new("script");
    if cfg!(target_os = "macos") {
        terminal.args(["-q", "/dev/null", "/bin/sh", "-c", script]);
    } else {
        terminal.args(["-qec", script, "/dev/null"]);
    }
    terminal
        .envs(home.list_variables())
        .env("DEEPWASH", env!("CARGO_BIN_EXE_deepwash"))
        .env("PID_FILE", locate_pid_file(home))
        .env("GROUP_FILE", locate_group_file(home))
        .env("SHELL", "/bin/sh")
        .env("TERM", "xterm-256color")
        .env("LC_ALL", "C.UTF-8")
        .envs(settings.variables.iter().copied())
        .env_remove("NO_COLOR")
        .env_remove("SUDO_UID");
    if !settings.is_in_sandbox {
        terminal.env_remove("DEEPWASH_SANDBOX");
    }
    terminal
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

impl LiveTerminal {
    pub fn open(home: &MadeUpHome, command: &str) -> Option<Self> {
        Self::open_with(home, command, &Settings::default())
    }

    pub fn open_with(home: &MadeUpHome, command: &str, settings: &Settings) -> Option<Self> {
        let (width, height) = settings.size;
        let longest_life = settings.longest_life_in_seconds;
        let script = format!(
            "echo $$ > \"$GROUP_FILE\"; \
             (sleep {longest_life}; kill -s KILL -- -$$) </dev/null >/dev/null 2>&1 & \
             stty rows {height} cols {width}; before=$(stty -g); {command}; code=$?; \
             [ \"$before\" = \"$(stty -g)\" ] && echo TERMINAL-AS-BEFORE; exit $code"
        );
        let Some(mut program) = start(home, &script, settings) else {
            report_not_run("the program 'script' is not installed");
            return None;
        };
        let keyboard = program.stdin.take().unwrap();
        let mut output = program.stdout.take().unwrap();
        let written = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&written);
        thread::spawn(move || {
            let mut bytes = [0; 4_096];
            while let Ok(count @ 1..) = output.read(&mut bytes) {
                recorder.lock().unwrap().extend(&bytes[..count]);
            }
        });
        Some(Self {
            program,
            keyboard,
            pid_file: locate_pid_file(home),
            group_file: locate_group_file(home),
            has_ended: false,
            written,
        })
    }

    pub fn look(&self) -> String {
        Screen::read(&self.written.lock().unwrap()).write()
    }

    pub fn wait_for(&self, wanted: &str) -> String {
        let started = Instant::now();
        loop {
            let screen = self.look();
            if screen.contains(wanted) {
                return screen;
            }
            assert!(started.elapsed() < DEADLINE, "no '{wanted}' in\n{screen}");
            thread::sleep(PAUSE);
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.keyboard.write_all(text.as_bytes()).unwrap();
        self.keyboard.flush().unwrap();
    }

    pub fn read_then_type(&mut self, wanted: &str, text: &str) {
        self.wait_for(wanted);
        thread::sleep(LONG_ENOUGH_TO_READ);
        self.type_text(text);
    }

    pub fn signal(&self, signal: &str) -> bool {
        send_signal(signal, &self.read_number())
    }

    pub fn read_number(&self) -> String {
        let number = fs::read_to_string(&self.pid_file).unwrap();
        number.trim().into()
    }

    pub fn close(&mut self) {
        self.program.kill().unwrap();
        self.program.wait().unwrap();
    }

    pub fn wait_for_the_end_after_closing(&self) {
        wait_until_gone(&self.read_number());
    }

    pub fn end(mut self) -> Ended {
        let started = Instant::now();
        let status = loop {
            if let Some(status) = self.program.try_wait().unwrap() {
                break status;
            }
            assert!(
                started.elapsed() < DEADLINE,
                "the program does not end:\n{}",
                self.look()
            );
            thread::sleep(PAUSE);
        };
        self.has_ended = true;
        thread::sleep(PAUSE * 10);
        let written = self.written.lock().unwrap();
        Ended {
            code: status.code().unwrap(),
            text: String::from_utf8_lossy(&written).into_owned(),
        }
    }
}

impl Drop for LiveTerminal {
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
fn send_signal(signal: &str, number: &str) -> bool {
    let sent = Command::new("kill")
        .args(["-s", signal, "--", number])
        .stderr(Stdio::null())
        .status();
    sent.is_ok_and(|status| status.success())
}

pub fn wait_until_gone(number: &str) {
    let started = Instant::now();
    while send_signal("0", number) {
        assert!(started.elapsed() < DEADLINE, "the program is still there");
        thread::sleep(PAUSE);
    }
}

impl Ended {
    pub fn used_the_screen(&self) -> bool {
        self.text.contains(ENTERS_THE_SCREEN)
    }

    pub fn read_what_follows_the_screen(&self) -> &str {
        let (_, after) = self
            .text
            .rsplit_once(LEAVES_THE_SCREEN)
            .unwrap_or_else(|| panic!("the screen was not left: {:?}", self.text));
        assert!(after.contains("TERMINAL-AS-BEFORE"), "{after:?}");
        assert!(after.contains("\u{1b}[?25h"), "{after:?}");
        let mouse_is_off = self.text.rfind("\u{1b}[?1000l");
        assert!(mouse_is_off > self.text.rfind("\u{1b}[?1000h"));
        after
    }
}
