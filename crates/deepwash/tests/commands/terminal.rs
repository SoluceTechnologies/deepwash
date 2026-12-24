use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::support::{MadeUpHome, is_there, report_not_run};

const QUESTION: &str = "[y/N]";
const CTRL_C: &str = "\u{3}";
const APPLY: &str = "\"$DEEPWASH\" purge --apply";

struct Terminal {
    home: MadeUpHome,
    target: PathBuf,
}

struct Screen {
    code: i32,
    text: String,
}

impl Terminal {
    fn open() -> Option<Self> {
        let home = MadeUpHome::new();
        let target = home.create_project("app");
        let terminal = Self { home, target };
        if terminal.run("true", "", "").is_none() {
            report_not_run("the program 'script' is not installed");
            return None;
        }
        Some(terminal)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the test runs the program inside a terminal made by another one"
    )]
    fn run(&self, command: &str, typed_early: &str, answer: &str) -> Option<Screen> {
        let mut terminal = Command::new("script")
            .args(["-qec", command, "/dev/null"])
            .envs(self.home.list_variables())
            .env("DEEPWASH", env!("CARGO_BIN_EXE_deepwash"))
            .env("RESULTS", self.locate_results())
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm")
            .env_remove("NO_COLOR")
            .env_remove("SUDO_UID")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut keyboard = terminal.stdin.take().unwrap();
        keyboard.write_all(typed_early.as_bytes()).unwrap();
        let mut output = terminal.stdout.take().unwrap();
        let (mut text, mut byte, mut is_answered) = (Vec::new(), [0], false);
        while output.read(&mut byte).unwrap() > 0 {
            text.push(byte[0]);
            if !is_answered && text.ends_with(QUESTION.as_bytes()) {
                keyboard.write_all(answer.as_bytes()).unwrap();
                is_answered = true;
            }
        }
        let status = terminal.wait().unwrap();
        Some(Screen {
            code: status.code().unwrap(),
            text: String::from_utf8_lossy(&text).into_owned(),
        })
    }

    fn locate_results(&self) -> PathBuf {
        self.home.sandbox.join("results")
    }

    fn is_untouched(&self) -> bool {
        is_there(&self.target.join("debug").join("app"))
    }
}

#[test]
fn a_terminal_asks_before_removing_and_shows_colours() {
    let Some(terminal) = Terminal::open() else {
        return;
    };
    let asked = terminal.run(APPLY, "", "\n").unwrap();
    assert_eq!(asked.code, 0, "{}", asked.text);
    assert!(asked.text.contains(QUESTION), "{}", asked.text);
    assert!(asked.text.contains("\x1b[32m[x]"), "{}", asked.text);
    for plain in [format!("{APPLY} --no-color"), format!("NO_COLOR=1 {APPLY}")] {
        let screen = terminal.run(&plain, "", "n\n").unwrap().text;
        assert!(!screen.contains('\x1b') && screen.contains("[x]"));
    }
    assert!(terminal.is_untouched());
    let accepted = terminal.run(APPLY, "", "y\n").unwrap();
    assert_eq!(accepted.code, 0, "{}", accepted.text);
    assert!(!is_there(&terminal.target));
}

#[test]
fn an_answer_typed_before_the_list_does_not_count() {
    let Some(terminal) = Terminal::open() else {
        return;
    };
    let late_start = format!("sleep 0.5; {APPLY}");
    let screen = terminal.run(&late_start, "y\ny\n", "\n").unwrap();
    assert_eq!(screen.code, 0, "{}", screen.text);
    assert!(screen.text.contains("Nothing was removed"));
    assert!(terminal.is_untouched());
}

#[test]
fn an_interruption_at_the_question_still_gives_the_document() {
    let Some(terminal) = Terminal::open() else {
        return;
    };
    let into_a_file = format!("{APPLY} --json >\"$RESULTS\"");
    let screen = terminal.run(&into_a_file, "", CTRL_C).unwrap();
    assert_eq!(screen.code, 130, "{}", screen.text);
    let document = fs::read(terminal.locate_results()).unwrap();
    let document: Value = serde_json::from_slice(&document).unwrap();
    assert_eq!(document["cancelled"], true);
    assert_eq!(document["totals"]["removal"], Value::Null);
    assert!(terminal.is_untouched());
}

#[test]
fn the_list_is_shown_when_the_results_go_to_a_file() {
    let Some(terminal) = Terminal::open() else {
        return;
    };
    let into_a_file = format!("{APPLY} >\"$RESULTS\"");
    let screen = terminal.run(&into_a_file, "", "n\n").unwrap();
    assert!(screen.text.contains("Ticked: 1 item"), "{}", screen.text);
    assert!(terminal.is_untouched());
}
