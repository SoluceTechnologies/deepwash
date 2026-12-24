use std::io::{Read, Write};
use std::process::{Command, Stdio};

use deepwash_fake_engine::{FakeEngine, Stock};

use super::support::list_changes;
use crate::support::{MadeUpHome, report_not_run};

const CTRL_C: &str = "\u{3}";
const YES_OR_NO: &str = "[y/N]";
const NAME_OF_THE_ENGINE: &str = "type the name of the engine";

struct Screen {
    code: i32,
    text: String,
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program inside a terminal made by another one"
)]
fn run(engine: &FakeEngine, options: &str, question: &str, answer: &str) -> Option<Screen> {
    let home = MadeUpHome::new();
    let command = format!("\"$DEEPWASH\" docker --host \"$ENGINE\" {options}");
    let mut terminal = Command::new("script")
        .args(["-qec", &command, "/dev/null"])
        .envs(home.list_variables())
        .env("DEEPWASH", env!("CARGO_BIN_EXE_deepwash"))
        .env("ENGINE", &engine.host)
        .env("SHELL", "/bin/sh")
        .env("TERM", "xterm")
        .env_remove("DEEPWASH_SANDBOX")
        .env_remove("SUDO_UID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut keyboard = terminal.stdin.take().unwrap();
    let mut output = terminal.stdout.take().unwrap();
    let (mut text, mut byte, mut is_answered) = (String::new(), [0], false);
    let mut bytes = Vec::new();
    while output.read(&mut byte).unwrap() > 0 {
        bytes.push(byte[0]);
        text = String::from_utf8_lossy(&bytes).into_owned();
        let is_asked = text.contains(question) && text.ends_with(' ');
        if !is_answered && is_asked {
            keyboard.write_all(answer.as_bytes()).unwrap();
            is_answered = true;
        }
    }
    let code = terminal.wait().unwrap().code().unwrap();
    Some(Screen { code, text })
}

fn has_a_terminal() -> bool {
    let engine = Stock::empty().serve();
    let has_one = run(&engine, "", YES_OR_NO, "").is_some();
    if !has_one {
        report_not_run("the program 'script' is not installed");
    }
    has_one
}

#[test]
fn everything_goes_only_when_the_name_of_the_engine_is_typed() {
    if !has_a_terminal() {
        return;
    }
    let engine = Stock::usual().serve();
    for (options, answer) in [
        ("--all --apply", "y\n"),
        ("--all --apply", "default\n"),
        ("--all --apply", "\n"),
        ("--all --apply --yes", "yes\n"),
    ] {
        let screen = run(&engine, options, NAME_OF_THE_ENGINE, answer).unwrap();
        assert_eq!(screen.code, 0, "{options} {}", screen.text);
        assert!(screen.text.contains("Nothing was removed"));
        assert!(screen.text.contains("run now and will be stopped: 1"));
        assert_eq!(list_changes(&engine), [""; 0], "{options} {answer:?}");
    }
    let name = format!("{}\n", engine.host);
    let screen = run(&engine, "--all --apply", NAME_OF_THE_ENGINE, &name).unwrap();
    assert_eq!(screen.code, 0, "{}", screen.text);
    assert_eq!(list_changes(&engine).len(), 12, "{}", screen.text);
}

#[test]
fn an_answer_that_never_comes_ends_with_ctrl_c() {
    if !has_a_terminal() {
        return;
    }
    let engine = Stock::usual().serve();
    for (options, question) in [
        ("--all --apply", NAME_OF_THE_ENGINE),
        ("--apply", YES_OR_NO),
    ] {
        let screen = run(&engine, options, question, CTRL_C).unwrap();
        assert_eq!(screen.code, 130, "{}", screen.text);
        assert_eq!(list_changes(&engine), [""; 0]);
    }
}

#[test]
fn the_question_repeats_what_the_containers_lose() {
    if !has_a_terminal() {
        return;
    }
    let engine = Stock::usual().serve();
    let screen = run(&engine, "--apply", YES_OR_NO, "n\n").unwrap();
    assert!(screen.text.contains("Remove 3 items"), "{}", screen.text);
    let lost = "lost for good: 2.1 MB";
    assert_eq!(screen.text.matches(lost).count(), 2, "{}", screen.text);
    assert_eq!(list_changes(&engine), [""; 0]);
}

#[test]
fn a_remote_engine_is_red_in_the_list_and_in_the_question() {
    if !has_a_terminal() {
        return;
    }
    let engine = Stock::usual().serve_on_the_network();
    let screen = run(&engine, "--apply", YES_OR_NO, "n\n").unwrap();
    let red = "\u{1b}[31mREMOTE Docker engine";
    assert_eq!(screen.text.matches(red).count(), 2, "{}", screen.text);
}
