use std::fs;
use std::io::{Read, Write};
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::screen::Screen;
use crate::guarded_script::{GuardedScript, send_signal};
pub use crate::guarded_script::{Settings, wait_until_gone};
use crate::support::{MadeUpHome, report_not_run};

const DEADLINE: Duration = Duration::from_secs(30);
pub const PURGE_THAT_TELLS_ITS_NUMBER: &str =
    "sh -c 'echo $$ > \"$PID_FILE\"; exec \"$DEEPWASH\" purge'";
const PAUSE: Duration = Duration::from_millis(10);
const LONG_ENOUGH_TO_READ: Duration = Duration::from_millis(1_300);
const LOOK_AT_THE_TERMINAL: &str = "look() { stty -a | tr ' ;' '\\n\\n' \
     | grep -E '^-?(echo|icanon|icrnl|iexten|isig|ixon|opost)$' | tr '\\n' ' '; }";
const ENTERS_THE_SCREEN: &str = "\u{1b}[?1049h";
const LEAVES_THE_SCREEN: &str = "\u{1b}[?1049l";

pub struct LiveTerminal {
    script: GuardedScript,
    keyboard: ChildStdin,
    written: Arc<Mutex<Vec<u8>>>,
}

pub struct Ended {
    pub code: i32,
    pub text: String,
}

impl LiveTerminal {
    pub fn open(home: &MadeUpHome, command: &str) -> Option<Self> {
        Self::open_with(home, command, &Settings::default())
    }

    pub fn open_with(home: &MadeUpHome, command: &str, settings: &Settings) -> Option<Self> {
        let (width, height) = settings.size;
        let command = format!(
            "stty rows {height} cols {width}; {LOOK_AT_THE_TERMINAL}; before=$(look); \
             {command}; code=$?; after=$(look); \
             if [ -n \"$before\" ] && [ \"$before\" = \"$after\" ]; then echo TERMINAL-AS-BEFORE; \
             else echo \"TERMINAL-CHANGED from $before to $after\"; stty -g; fi; exit $code"
        );
        let Some(mut script) = GuardedScript::start(home, &command, settings) else {
            report_not_run("the program 'script' is not installed");
            return None;
        };
        let keyboard = script.program.stdin.take().unwrap();
        let mut output = script.program.stdout.take().unwrap();
        let written = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&written);
        thread::spawn(move || {
            let mut bytes = [0; 4_096];
            while let Ok(count @ 1..) = output.read(&mut bytes) {
                recorder.lock().unwrap().extend(&bytes[..count]);
            }
        });
        Some(Self {
            script,
            keyboard,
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
            if shows(&screen, wanted) {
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
        let number = fs::read_to_string(&self.script.pid_file).unwrap();
        number.trim().into()
    }

    pub fn close(&mut self) {
        self.script.program.kill().unwrap();
        self.script.program.wait().unwrap();
    }

    pub fn wait_for_the_end_after_closing(&self) {
        wait_until_gone(&self.read_number());
    }

    pub fn end(mut self) -> Ended {
        let code = self.script.wait_for_the_end();
        let code = code.unwrap_or_else(|| panic!("the program does not end:\n{}", self.look()));
        thread::sleep(PAUSE * 10);
        let written = self.written.lock().unwrap();
        Ended {
            code,
            text: String::from_utf8_lossy(&written).into_owned(),
        }
    }
}

pub fn shows(screen: &str, text: &str) -> bool {
    let leave_out_spaces = |text: &str| text.split_whitespace().collect::<String>();
    let lines = screen.lines().map(|line| line.rsplit('│').next());
    let panel: String = lines.flatten().map(leave_out_spaces).collect();
    screen.contains(text) || panel.contains(&leave_out_spaces(text))
}

#[test]
fn a_path_that_a_page_cuts_in_two_lines_is_found() {
    let screen = "  3 Docker   │      sudo\n\
                  \u{20} 4 Purge    │      /home/runner/work/system/usr\n\
                  \u{20} 5 History  │      /bin/apt-get -o";
    assert!(shows(screen, "system/usr/bin/apt-get -o"));
    assert!(shows(screen, "3 Docker"));
    assert!(!shows(screen, "usr/sbin/apt-get"));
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
