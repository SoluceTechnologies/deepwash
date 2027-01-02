use std::time::Duration;

use crate::exec::owner::OwnerError;
use crate::exec::owner::command_line::quote;
#[cfg(unix)]
use crate::exec::owner::command_line::write_for_a_person;
use crate::exec::owner::error::cut_to_the_last_lines;
use crate::exec::owner::run::count_what_went;
use crate::model::Size;
use crate::safety::System;

#[test]
fn a_word_is_quoted_for_the_shell_of_its_system() {
    for (word, unix, windows) in [
        ("clean", "clean", "clean"),
        (
            "/home/Zo\u{e9} M/uv",
            "'/home/Zo\u{e9} M/uv'",
            "\"/home/Zo\u{e9} M/uv\"",
        ),
        ("a;b", "'a;b'", "\"a;b\""),
        ("it's", r"'it'\''s'", "\"it's\""),
        ("", "''", "\"\""),
        ("a\u{1b}b", "'a\u{fffd}b'", "\"a\u{fffd}b\""),
    ] {
        assert_eq!(quote(word, System::Linux), unix);
        assert_eq!(quote(word, System::Windows), windows);
    }
}

#[test]
fn what_went_is_the_difference_and_keeps_its_certainty() {
    let (exact, least) = (Size::Exact, Size::AtLeast);
    for (before, after, went) in [
        (exact(10), exact(4), exact(6)),
        (exact(4), exact(10), exact(0)),
        (least(10), least(4), least(6)),
        (least(10), exact(4), least(6)),
        (exact(10), least(4), Size::Unknown),
        (Size::Estimated(10), exact(4), Size::Estimated(6)),
        (Size::Unknown, exact(0), Size::Unknown),
        (exact(10), Size::Unknown, Size::Unknown),
    ] {
        assert_eq!(count_what_went(before, after), went, "{before:?} {after:?}");
    }
}

#[test]
fn the_last_words_of_a_program_are_cleaned_and_cut() {
    let lines: String = (0..20).map(|line| format!("line {line}\n")).collect();
    assert_eq!(
        cut_to_the_last_lines(&lines),
        "line 15 / line 16 / line 17 / line 18 / line 19"
    );
    assert_eq!(
        cut_to_the_last_lines("bad\u{1b}[31m\n\n"),
        "bad\u{fffd}[31m"
    );
    assert_eq!(cut_to_the_last_lines(&"x".repeat(9_000)).len(), 500);
}

#[test]
fn a_program_that_is_too_slow_is_not_known() {
    let error = OwnerError::TooSlow {
        program: "apt-get".into(),
        limit: Duration::from_secs(300),
    };
    assert_eq!(
        error.to_string(),
        "apt-get did not end within 300 s, so Deepwash waits no longer. It goes on without Deepwash, and what it removes is not known"
    );
}

#[cfg(unix)]
#[test]
fn a_variable_before_a_program_stays_one_for_a_shell() {
    let words = ["NIX_CONFIG=a = b", "/usr/bin/tool", "KEEP=a b", "--dir=x y"];
    let words = words.map(str::to_string);
    assert_eq!(
        write_for_a_person(&words),
        "NIX_CONFIG='a = b' /usr/bin/tool 'KEEP=a b' '--dir=x y'"
    );
}
