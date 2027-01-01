use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use serde_json::Value;

use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings, wait_until_gone};
use crate::support::{MadeUpHome, is_there, report_not_run};

const QUESTION: &str = "[y/N]";
const CTRL_C: &str = "\u{3}";
const APPLY: &str = "\"$DEEPWASH\" purge --apply";

struct Terminal {
    home: MadeUpHome,
    target: PathBuf,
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

    fn run(&self, command: &str, typed_early: &str, typed: &str) -> Option<Answered> {
        let results = self.locate_results();
        let settings = Settings {
            variables: &[("RESULTS", results.to_str().unwrap()), ("TERM", "xterm")],
            ..Settings::default()
        };
        let script = GuardedScript::start(&self.home, command, &settings)?;
        let is_asked = |text: &[u8]| text.ends_with(QUESTION.as_bytes());
        Some(answer(script, typed_early, is_asked, typed))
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
    assert!(screen.text.contains("Selected: 1 item"), "{}", screen.text);
    assert!(terminal.is_untouched());
}

#[test]
fn a_question_that_nobody_answers_leaves_no_program_behind() {
    let Some(terminal) = Terminal::open() else {
        return;
    };
    let ignores_its_end = "trap '' HUP TERM; echo $$ > \"$PID_FILE\"";
    let command = format!("{ignores_its_end}; {APPLY}");
    let script = GuardedScript::start(&terminal.home, &command, &Settings::default()).unwrap();
    let pid_file = script.pid_file.clone();
    let failure = catch_unwind(AssertUnwindSafe(move || {
        let never = |text: &[u8]| {
            assert!(!text.ends_with(QUESTION.as_bytes()), "asked by a test");
            false
        };
        answer(script, "", never, "");
    }));
    assert!(failure.is_err());
    wait_until_gone(fs::read_to_string(pid_file).unwrap().trim());
    assert!(terminal.is_untouched());
}
