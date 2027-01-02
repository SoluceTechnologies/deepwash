use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;

use super::{describe_report, describe_result};
use crate::out::text::Painter;
use crate::out::way_out::WayOut;
use crate::run::ItemResult;

const EVERY_CERTAINTY: [(Size, &str); 4] = [
    (Size::Exact(2_000), "  2 KB\n"),
    (Size::AtLeast(2_000), "  at least 2 KB\n"),
    (Size::Estimated(2_000), "  estimated 2 KB\n"),
    (Size::Unknown, "  unknown size\n"),
];

#[test]
fn a_removed_item_shows_the_certainty_of_what_it_freed() {
    for (freed, expected) in EVERY_CERTAINTY {
        let outcome = Outcome::Removed;
        let result = ItemResult { outcome, freed };
        let text = describe_result("image", None, &result, (WayOut::ForGood, Painter::plain()));
        assert!(text.ends_with(expected), "{text}");
    }
}

#[test]
fn the_total_shows_its_certainty() {
    for (freed, expected) in [
        (Size::Exact(2_000), "Removed 1 item, 2 KB."),
        (Size::Estimated(2_000), "Removed 1 item, estimated 2 KB."),
    ] {
        let report = Report {
            removed: 1,
            freed,
            ..Report::default()
        };
        let text = describe_report(&report, WayOut::ForGood, Painter::plain());
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn what_changed_while_it_was_moved_is_named() {
    let report = Report {
        trashed: 2,
        changed_on_the_way: vec!["videos/\u{1b}2019".into()],
        not_looked_at_again: vec!["music".into()],
        ..Report::default()
    };
    let text = describe_report(&report, WayOut::ToTheTrash, Painter::plain());
    let expected = "Something in 'videos/\u{fffd}2019' changed while it was moved.";
    assert!(text.contains(expected), "{text}");
    let expected = "'music' could not be looked at again in the Trash";
    assert!(text.contains(expected), "{text}");
}

#[test]
fn what_waits_in_the_trash_is_never_counted_as_freed() {
    let outcome = Outcome::Trashed;
    let freed = Size::Exact(0);
    let text = describe_result(
        "setup.iso",
        None,
        &ItemResult { outcome, freed },
        (WayOut::ForGood, Painter::plain()),
    );
    assert_eq!(text, "trashed  setup.iso  in the Trash\n");
    let report = Report {
        trashed: 1,
        in_trash: Size::Exact(2_000),
        ..Report::default()
    };
    let text = describe_report(&report, WayOut::ToTheTrash, Painter::plain());
    assert!(!text.contains("Removed"), "{text}");
    assert!(text.contains("Skipped: 0. Failed: 0."), "{text}");
    let expected = "Moved to the Trash: 1 item, 2 KB. That space is free when the Trash is emptied. Until then, your file manager can put it back.";
    assert!(text.contains(expected), "{text}");
    let report = Report {
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        ..report
    };
    let text = describe_report(&report, WayOut::ToTheTrash, Painter::plain());
    let expected = "Moved to the Trash at /home/zoe/.local/share/Trash: 1 item, 2 KB.";
    assert!(text.contains(expected), "{text}");
    let report = Report {
        removed: 1,
        free_space_gain: Some(5_000),
        ..report
    };
    let text = describe_report(&report, WayOut::ToTheTrash, Painter::plain());
    let expected = "Removed 1 item, 0 B. Skipped: 0. Failed: 0.\nMoved to the Trash at";
    assert!(text.contains(expected), "{text}");
    assert!(text.contains("The disk has 5 KB more free space"), "{text}");
    assert!(
        !describe_report(&Report::default(), WayOut::ForGood, Painter::plain()).contains("Trash")
    );
}

#[test]
fn a_run_that_moved_nothing_says_so_and_nothing_about_the_disk() {
    let report = Report {
        skipped: 1,
        free_space_gain: Some(4_096),
        ..Report::default()
    };
    let text = describe_report(&report, WayOut::ToTheTrash, Painter::plain());
    let expected = "\nNothing was moved to the Trash. Skipped: 1. Failed: 0.\n";
    assert_eq!(text, expected);
    let unclear = Report {
        failed: 1,
        freed: Size::Unknown,
        ..Report::default()
    };
    let text = describe_report(&unclear, WayOut::ToTheTrash, Painter::plain());
    assert!(text.contains("It is not certain what was moved"), "{text}");
}

#[test]
fn the_report_names_the_applications_that_need_a_restart() {
    let report = Report {
        removed: 1,
        restart_needed_by: vec!["Draw".into()],
        ..Report::default()
    };
    let text = describe_report(&report, WayOut::ForGood, Painter::plain());
    assert!(
        text.contains("Restart the computer to finish the removal of 'Draw'."),
        "{text}"
    );
}

#[test]
fn a_task_is_done_and_names_no_size() {
    let result = ItemResult {
        outcome: Outcome::Removed,
        freed: Size::Exact(0),
    };
    let how = (WayOut::ByTasks, Painter::plain());
    let text = describe_result("dns-cache", Some("Forget the addresses"), &result, how);
    assert!(
        text.starts_with("done     Forget the addresses\n"),
        "{text}"
    );
    let report = Report {
        removed: 1,
        free_space_gain: Some(-4_096),
        ..Report::default()
    };
    let text = describe_report(&report, WayOut::ByTasks, Painter::plain());
    assert_eq!(text, "\nDone: 1 task. Skipped: 0. Failed: 0.\n");
}
