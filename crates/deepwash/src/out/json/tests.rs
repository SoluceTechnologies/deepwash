use std::time::{Duration, UNIX_EPOCH};

use deepwash_core::model::Size;

use super::document::{Totals, escape_hidden_characters};
use super::entries::{Certainty, SizeEntry, count_seconds};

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
