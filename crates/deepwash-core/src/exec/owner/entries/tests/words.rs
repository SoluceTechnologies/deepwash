use std::io;
use std::path::PathBuf;

use crate::exec::RemovalError;
use crate::exec::apply::explain_owner_error;
use crate::exec::owner::OwnerError;
use crate::exec::owner::answer::accepts_values;
use crate::exec::owner::entries::EntryAnswer;
use crate::exec::owner::table::TABLE;
use crate::journal::Outcome;
use crate::model::Size;

fn read(output: Option<&str>) -> Result<(), OwnerError> {
    EntryAnswer::read(output, Some("sudo: not allowed"))
}

#[test]
fn an_answer_is_one_line_that_says_what_became_of_the_entry() {
    let removed = EntryAnswer::Removed.write();
    assert_eq!(removed, r#"{"outcome":"removed"}"#);
    read(Some(&format!("{removed}\n"))).unwrap();
    let left = EntryAnswer::leave_whole("it changed");
    assert_eq!(
        left.write(),
        r#"{"outcome":"left_whole","reason":"it changed"}"#
    );
    let explained = explain_owner_error(read(Some(&left.write())).unwrap_err());
    assert_eq!(explained.outcome, Outcome::Skipped("it changed".into()));
    let partly = EntryAnswer::PartlyGone {
        reason: "a file stays".into(),
    };
    let explained = explain_owner_error(read(Some(&partly.write())).unwrap_err());
    assert_eq!(explained.outcome, Outcome::Failed("a file stays".into()));
    assert_eq!(explained.freed, Size::Unknown);
}

#[test]
fn a_child_without_a_usable_answer_is_reported_as_not_known() {
    let removed = EntryAnswer::Removed.write();
    let twice = format!("{removed}\n{removed}\n");
    let after_another_text = format!("sudo: a warning\n{removed}\n");
    for output in [
        None,
        Some(""),
        Some("\n"),
        Some("removed\n"),
        Some(r#"{"outcome":"gone"}"#),
        Some(&twice),
        Some(&after_another_text),
    ] {
        let explained = explain_owner_error(read(output).unwrap_err());
        let Outcome::Failed(reason) = &explained.outcome else {
            panic!("{output:?}: {explained:?}");
        };
        assert!(
            reason.contains("What it removed is not known"),
            "{output:?}: {reason}"
        );
        assert_eq!(explained.freed, Size::Unknown);
    }
}

#[test]
fn a_child_that_sudo_refused_repeats_what_sudo_said() {
    let explained = explain_owner_error(read(Some("")).unwrap_err());
    let Outcome::Failed(reason) = explained.outcome else {
        panic!("{:?}", explained.outcome);
    };
    assert!(
        reason.contains("Its last words: sudo: not allowed"),
        "{reason}"
    );
}

#[test]
fn a_removal_that_stopped_in_the_middle_is_never_told_as_left_whole() {
    let (item, place) = (PathBuf::from("/tool"), PathBuf::from("/tool/deep"));
    let source = || io::Error::other("busy");
    let partly = RemovalError::PartlyRemoved {
        item: item.clone(),
        place: place.clone(),
        source: source(),
    };
    let whole = RemovalError::NotRemoved {
        item,
        place,
        source: source(),
    };
    assert!(matches!(
        EntryAnswer::tell(&partly),
        EntryAnswer::PartlyGone { .. }
    ));
    assert!(matches!(
        EntryAnswer::tell(&whole),
        EntryAnswer::LeftWhole { .. }
    ));
}

#[test]
fn only_a_plain_name_and_a_fingerprint_are_accepted() {
    let rows = TABLE.iter().filter(|row| row.removes_entries());
    let rows: Vec<_> = rows.collect();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let accepts = |values: &[&str]| {
            let values: Vec<String> = values.iter().map(|value| (*value).into()).collect();
            accepts_values(row.question.as_ref(), &values)
        };
        assert!(accepts(&["com.example.tool", "1f-2a-3-4"]));
        for name in ["", ".", "..", "a/b", "a\\b", "{1}", "a\nb"] {
            assert!(!accepts(&[name, "1f-2a-3-4"]), "{name:?}");
        }
        for fingerprint in ["", "1f 2a", "--help=x", "../x", &"1".repeat(121)] {
            assert!(!accepts(&["tool", fingerprint]), "{fingerprint:?}");
        }
        assert!(!accepts(&[]) && !accepts(&["tool"]) && !accepts(&["a", "1", "2"]));
    }
}

#[test]
fn the_rows_say_in_the_list_of_rules_what_runs_and_where() {
    let mut rows = TABLE.iter().filter(|row| row.removes_entries());
    let of_macos = rows.next().unwrap();
    let words = [
        "deepwash",
        "elevated",
        "system-caches",
        "--expect",
        "FINGERPRINT",
    ];
    assert_eq!(of_macos.list_words(), words);
    assert_eq!(of_macos.write_folder(), "/Library/Caches/NAME");
    let of_windows = rows.next().unwrap();
    assert!(of_windows.list_words().is_empty());
    assert_eq!(of_windows.write_folder(), "%SystemRoot%/Temp/NAME");
}
