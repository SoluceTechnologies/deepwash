use std::time::{Duration, UNIX_EPOCH};

use deepwash_core::exec::Report;
use deepwash_core::model::Size;

use super::describe_run;
use super::document::{RemovalTotals, Totals, escape_hidden_characters};
use super::entries::{Certainty, FreedEntry, SizeEntry, count_seconds};
use crate::cli::Global;
use crate::exit::Exit;
use crate::run::Findings;

#[test]
fn an_unknown_size_has_no_number() {
    let unknown = SizeEntry::from(Size::Unknown);
    assert_eq!(
        (unknown.bytes, unknown.certainty),
        (None, Certainty::Unknown)
    );
    let partial = SizeEntry::from(Size::AtLeast(5));
    assert_eq!(
        (partial.bytes, partial.certainty),
        (Some(5), Certainty::AtLeast)
    );
}

#[test]
fn a_total_of_estimates_is_marked_as_an_estimate() {
    let total = SizeEntry::from(Size::Estimated(500) + Size::Estimated(500));
    let expected = serde_json::json!({ "bytes": 1_000, "certainty": "estimated" });
    assert_eq!(serde_json::to_value(total).unwrap(), expected);
}

#[test]
fn what_was_freed_names_its_certainty_only_when_it_is_not_exact() {
    for (freed, expected) in [
        (Size::Exact(5), r#"{"bytes":5}"#),
        (Size::Estimated(5), r#"{"bytes":5,"certainty":"estimated"}"#),
        (Size::Unknown, r#"{"bytes":null,"certainty":"unknown"}"#),
    ] {
        let entry = FreedEntry::from(freed);
        assert_eq!(serde_json::to_string(&entry).unwrap(), expected);
    }
}

#[test]
fn an_exact_removal_reads_as_it_always_did() {
    let totals = RemovalTotals {
        removed: 1,
        skipped: 2,
        failed: 3,
        trashed: 6,
        freed: Size::Exact(4).into(),
        free_space_gain: Some(5),
        in_trash_at: None,
        restart_needed_by: Vec::new(),
        still_there: Vec::new(),
    };
    let expected =
        r#"{"removed":1,"skipped":2,"failed":3,"trashed":6,"bytes":4,"free_space_gain":5}"#;
    assert_eq!(serde_json::to_string(&totals).unwrap(), expected);
}

#[test]
fn the_trash_that_was_used_is_named_in_the_document() {
    let report = Report {
        trashed: 1,
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        ..Report::default()
    };
    let findings = Findings {
        report: Some(report),
        ..Findings::default()
    };
    let document = describe_run("clean", &Global::default(), &findings, None, Exit::Success);
    let text = document.render().unwrap();
    assert!(
        text.contains(r#""in_trash_at": "/home/zoe/.local/share/Trash""#),
        "{text}"
    );
}

#[test]
fn a_document_without_items_has_a_size_of_zero() {
    let totals = Totals::default();
    assert_eq!(totals.ticked_size, SizeEntry::from(Size::Exact(0)));
}

#[test]
fn characters_that_act_on_a_terminal_are_escaped_and_read_back_unchanged() {
    let name = "é 名\u{7f}\u{9b}2J\u{202e}\u{fffd}\u{1b}\n";
    let json = serde_json::to_string(name).unwrap();
    let escaped = escape_hidden_characters(&json);
    assert_eq!(escaped, "\"é 名\\u007f\\u009b2J\\u202e\u{fffd}\\u001b\\n\"");
    assert_eq!(serde_json::from_str::<String>(&escaped).unwrap(), name);
}

#[test]
fn a_date_before_1970_is_negative() {
    assert_eq!(count_seconds(UNIX_EPOCH - Duration::from_secs(5)), -5);
    assert_eq!(count_seconds(UNIX_EPOCH + Duration::from_secs(5)), 5);
}

#[test]
fn every_character_survives_the_escaping() {
    let characters: String = ('\0'..=char::MAX).collect();
    let json = serde_json::to_string(&characters).unwrap();
    let read: String = serde_json::from_str(&escape_hidden_characters(&json)).unwrap();
    assert!(read == characters);
}
