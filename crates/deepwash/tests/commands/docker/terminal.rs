use deepwash_fake_engine::{FakeEngine, Stock};

use super::support::list_changes;
use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings};
use crate::support::{MadeUpHome, report_not_run};

const CTRL_C: &str = "\u{3}";
const YES_OR_NO: &str = "[y/N]";
const NAME_OF_THE_ENGINE: &str = "type the name of the engine";

fn run(engine: &FakeEngine, options: &str, question: &str, typed: &str) -> Option<Answered> {
    let home = MadeUpHome::new();
    let command = format!("\"$DEEPWASH\" docker --host \"$ENGINE\" {options}");
    let settings = Settings {
        variables: &[("ENGINE", &engine.host), ("TERM", "xterm")],
        is_for_an_engine: true,
        ..Settings::default()
    };
    let script = GuardedScript::start(&home, &command, &settings)?;
    let is_asked = |text: &[u8]| {
        let text = String::from_utf8_lossy(text);
        text.contains(question) && text.ends_with(' ')
    };
    Some(answer(script, "", is_asked, typed))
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
    assert!(
        screen.text.contains("Permanently remove 3 items"),
        "{}",
        screen.text
    );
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
