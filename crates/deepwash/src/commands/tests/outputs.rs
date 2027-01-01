use std::io::{self, Write};

use deepwash_core::model::CancelToken;

use super::fixtures::{Streams, create_project, find_made_up_home, talk_through};
use crate::exit::Exit;

const LIST: &str = "Selected: 1 item";
const QUESTION: &str = "[y/N]";
const SUMMARY: &str = "Removed 1 item";

struct FullDisk {
    written: Vec<u8>,
    breaks_at: &'static str,
}

impl Write for FullDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if String::from_utf8_lossy(bytes).contains(self.breaks_at) {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.written.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Talk {
    exit: Exit,
    results: String,
    messages: String,
}

fn accept_with(arguments: &[&str], breaks: [&'static str; 2], are_results_on_screen: bool) -> Talk {
    let [mut results, mut messages] = breaks.map(|breaks_at| FullDisk {
        written: Vec::new(),
        breaks_at,
    });
    let streams = Streams {
        results: &mut results,
        messages: &mut messages,
        are_results_on_screen,
    };
    let exit = talk_through(streams, arguments, &CancelToken::new(), &|| Ok("y".into()));
    Talk {
        exit,
        results: String::from_utf8(results.written).unwrap(),
        messages: String::from_utf8(messages.written).unwrap(),
    }
}

const NEVER: &str = "this text is never written";

#[test]
fn a_list_or_a_question_that_cannot_be_written_stops_the_run() {
    let Some(home) = find_made_up_home(
        "commands::tests::outputs::a_list_or_a_question_that_cannot_be_written_stops_the_run",
    ) else {
        return;
    };
    let target = create_project(&home);
    for (arguments, breaks, are_results_on_screen) in [
        (&["--apply"][..], [LIST, NEVER], true),
        (&["--apply"], [NEVER, QUESTION], true),
        (&["--apply"], [NEVER, LIST], false),
        (&["--apply", "--json"], [NEVER, LIST], true),
        (&["--apply", "--json"], [NEVER, QUESTION], true),
    ] {
        let talk = accept_with(arguments, breaks, are_results_on_screen);
        assert_eq!(talk.exit, Exit::Refused, "{arguments:?} {breaks:?}");
        assert!(talk.messages.contains("cannot be shown"));
        assert!(target.join("app").exists(), "{arguments:?} {breaks:?}");
    }
}

#[test]
fn the_list_is_on_the_screen_when_the_results_go_to_a_file() {
    let Some(home) = find_made_up_home(
        "commands::tests::outputs::the_list_is_on_the_screen_when_the_results_go_to_a_file",
    ) else {
        return;
    };
    let target = create_project(&home);
    let talk = accept_with(&["--apply"], [NEVER, NEVER], false);
    let list = talk.messages.find(LIST).unwrap();
    assert!(list < talk.messages.find(QUESTION).unwrap());
    assert!(talk.results.contains(LIST));
    assert!(!target.exists());

    create_project(&home);
    let on_screen = accept_with(&["--apply"], [NEVER, NEVER], true);
    assert!(!on_screen.messages.contains(LIST));
    create_project(&home);
    let without_question = accept_with(&["--apply", "--yes"], [NEVER, NEVER], false);
    assert!(!without_question.messages.contains(LIST));
}

#[test]
fn a_summary_that_cannot_be_written_is_not_a_success() {
    let Some(home) = find_made_up_home(
        "commands::tests::outputs::a_summary_that_cannot_be_written_is_not_a_success",
    ) else {
        return;
    };
    for arguments in [&["--apply"][..], &["--apply", "--json"]] {
        let target = create_project(&home);
        let breaks_at = if arguments.len() == 1 {
            SUMMARY
        } else {
            "schema_version"
        };
        let talk = accept_with(arguments, [breaks_at, NEVER], true);
        assert_eq!(talk.exit, Exit::SomeFailed, "{arguments:?}");
        assert!(talk.messages.contains("cannot be written"));
        assert!(!target.exists());
    }
}
