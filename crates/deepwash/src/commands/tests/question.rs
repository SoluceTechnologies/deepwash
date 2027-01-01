use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use deepwash_core::model::CancelToken;

use super::fixtures::{Conversation, answer, create_project, find_made_up_home, talk};
use crate::exit::Exit;

const QUESTION: &str = "[y/N]";

fn list_journals(home: &Path) -> [PathBuf; 3] {
    let on_macos = home.join("Library").join("Logs").join("deepwash");
    let on_linux = home.join("own").join("deepwash");
    let on_windows = on_linux.join("log");
    [on_macos, on_linux, on_windows].map(|state| state.join("journal.jsonl"))
}

fn break_journal(home: &Path) {
    for journal in list_journals(home) {
        fs::create_dir_all(journal).unwrap();
    }
}

fn is_asked(conversation: &Conversation) -> bool {
    conversation.messages.contains(QUESTION)
}

#[test]
fn only_a_clear_yes_removes() {
    let Some(home) = find_made_up_home("commands::tests::question::only_a_clear_yes_removes")
    else {
        return;
    };
    let target = create_project(&home);
    for text in [
        "",
        "\n",
        "n\n",
        "no\n",
        "yes please\n",
        "o\n",
        "\u{1b}[Ay\n",
    ] {
        let refused = answer(&["--apply"], text);
        assert_eq!(refused.exit, Exit::Success, "{text:?}");
        assert!(is_asked(&refused), "{}", refused.messages);
        assert!(refused.messages.contains("Permanently remove 1 item ("));
        assert!(refused.messages.ends_with("Nothing was removed.\n"));
        assert!(refused.results.contains("[x]"), "{}", refused.results);
        assert!(target.join("app").exists(), "{text:?}");
    }
    let unreadable = talk(&["--apply"], &CancelToken::new(), &|| {
        Err(io::Error::other("no terminal"))
    });
    assert_eq!(unreadable.exit, Exit::Success);
    assert!(target.join("app").exists());

    let accepted = answer(&["--apply"], " Yes\r\n");
    assert_eq!(accepted.exit, Exit::Success, "{}", accepted.messages);
    assert!(!target.exists());
}

#[test]
fn nothing_is_asked_without_a_reason() {
    let Some(home) =
        find_made_up_home("commands::tests::question::nothing_is_asked_without_a_reason")
    else {
        return;
    };
    let was_asked = AtomicBool::new(false);
    let read_answer = || {
        was_asked.store(true, Ordering::Relaxed);
        Ok("y".to_string())
    };
    let run = |arguments: &[&str]| talk(arguments, &CancelToken::new(), &read_answer);
    assert!(!is_asked(&run(&["--apply"])));
    let target = create_project(&home);
    assert!(!is_asked(&run(&[])));
    assert!(!is_asked(&run(&["--apply", "--dry-run"])));
    assert!(target.exists());
    assert!(!is_asked(&run(&["--apply", "--yes"])));
    assert!(!target.exists());
    assert!(!was_asked.load(Ordering::Relaxed));
}

#[test]
fn a_journal_that_cannot_be_written_is_part_of_the_question() {
    let Some(home) = find_made_up_home(
        "commands::tests::question::a_journal_that_cannot_be_written_is_part_of_the_question",
    ) else {
        return;
    };
    let target = create_project(&home);
    break_journal(&home);
    let refused = answer(&["--apply", "--yes"], "y");
    assert_eq!(refused.exit, Exit::Refused);
    assert!(target.exists());
    let asked = answer(&["--apply"], "\n");
    assert!(asked.messages.contains("will not be written down"));
    assert!(target.exists());
    assert_eq!(answer(&["--apply"], "y").exit, Exit::Success);
    assert!(!target.exists());
}

#[test]
fn with_json_the_list_and_the_question_are_messages() {
    let Some(home) = find_made_up_home(
        "commands::tests::question::with_json_the_list_and_the_question_are_messages",
    ) else {
        return;
    };
    let target = create_project(&home);
    for (text, stays) in [("\n", true), ("y\n", false)] {
        let conversation = answer(&["--apply", "--json"], text);
        assert!(is_asked(&conversation));
        assert!(conversation.messages.contains("[x]"));
        let document: serde_json::Value = serde_json::from_str(&conversation.results).unwrap();
        assert_eq!(document["totals"]["removal"].is_null(), stays);
        assert_eq!(target.exists(), stays);
    }
}

#[test]
fn a_journal_that_fails_after_the_question_follows_the_option() {
    let Some(home) = find_made_up_home(
        "commands::tests::question::a_journal_that_fails_after_the_question_follows_the_option",
    ) else {
        return;
    };
    let target = create_project(&home);
    let journals = list_journals(&home);
    let break_then_accept = || {
        let opened = journals.iter().find(|journal| journal.is_file());
        fs::remove_file(opened.unwrap()).unwrap();
        break_journal(&home);
        Ok("y".to_string())
    };
    let run = |arguments: &[&str]| talk(arguments, &CancelToken::new(), &break_then_accept);
    let strict = run(&["--apply"]);
    assert_eq!(strict.exit, Exit::SomeFailed, "{}", strict.results);
    assert!(strict.results.contains("--no-journal"));
    assert!(target.join("app").exists());

    for journal in list_journals(&home) {
        fs::remove_dir(journal).unwrap();
    }
    let lenient = run(&["--apply", "--no-journal"]);
    assert_eq!(lenient.exit, Exit::Success, "{}", lenient.results);
    assert_eq!(lenient.messages.matches("warning:").count(), 1);
    let warning = "warning: the history of this run is incomplete";
    assert!(lenient.messages.contains(warning), "{}", lenient.messages);
    assert!(!target.exists());
}
