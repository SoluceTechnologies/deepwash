use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use super::cleaning::Cleaning;
use crate::exec::apply::owner_items::explain;
use crate::exec::owner::{LastWords, OwnerError};
use crate::journal::Outcome;
use crate::model::Size;

#[test]
fn commands_run_one_by_one_after_the_folders() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    let other = cleaning.system.in_home(".cache/other");
    cleaning.system.fill(&other, 10);
    cleaning.add_cache(&other);
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(applied.report.removed, 3, "{:?}", applied.outcomes);
    assert_eq!(
        applied.list_started(),
        [
            other.to_str().unwrap(),
            "owner:uv-cache-clean",
            "owner:apt-clean"
        ]
    );
    assert_eq!(cleaning.system.read("order"), "uv\napt\n");
    let (_, freed) = &applied.outcomes["owner:uv-cache-clean"];
    assert!(matches!(freed, Size::Exact(20_000..)), "{freed:?}");
}

#[test]
fn the_journal_holds_the_command_before_it_runs() {
    let mut cleaning = Cleaning::new();
    let journal = cleaning.workshop.journal_file();
    let script = format!("/bin/cp '{}' seen", journal.display());
    cleaning.add_uv(&script);
    let words = cleaning.workshop.plan.items[0].target.clone();
    let words = words.find_command_line().unwrap();
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(*applied.outcome("owner:uv-cache-clean"), Outcome::Removed);
    let seen: serde_json::Value = serde_json::from_str(&cleaning.system.read("seen")).unwrap();
    assert_eq!(seen["phase"], "begin");
    assert_eq!(seen["kind"], "command");
    assert_eq!(seen["command"], serde_json::json!(words));
}

#[test]
fn cancel_does_not_cut_a_command_and_reports_the_others() {
    let mut cleaning = Cleaning::new();
    cleaning.add_uv(
        "true > started; while [ ! -e cancelled ]; do /bin/sleep 0.01; done; echo uv >> order",
    );
    cleaning.add_apt("echo apt >> order");
    let cancel = cleaning.workshop.cancel.clone();
    let root = cleaning.system.root.clone();
    let waiter = thread::spawn(move || {
        let gives_up = Instant::now() + Duration::from_secs(20);
        while !root.join("started").exists() && Instant::now() < gives_up {
            thread::sleep(Duration::from_millis(5));
        }
        cancel.cancel();
        fs::write(root.join("cancelled"), "").unwrap();
    });
    let applied = cleaning.workshop.apply_everything();
    waiter.join().unwrap();
    assert_eq!(*applied.outcome("owner:uv-cache-clean"), Outcome::Removed);
    let reason = applied.explain_skip("owner:apt-clean");
    assert!(reason.contains("cancelled"), "{reason}");
    assert!(applied.report.cancelled);
    assert_eq!(cleaning.system.read("order"), "uv\n");
}

#[test]
fn a_failed_command_stops_no_other_one_and_freed_an_unknown_size() {
    let mut cleaning = Cleaning::new();
    cleaning.add_uv("echo broken >&2; exit 2");
    cleaning.add_apt("echo apt >> order");
    let applied = cleaning.workshop.apply_everything();
    let (outcome, freed) = &applied.outcomes["owner:uv-cache-clean"];
    assert!(matches!(outcome, Outcome::Failed(reason) if reason.contains("broken")));
    assert_eq!(*freed, Size::Unknown);
    assert_eq!(*applied.outcome("owner:apt-clean"), Outcome::Removed);
}

#[test]
fn only_a_command_that_surely_did_not_start_left_everything() {
    let program = || String::from("uv");
    let limit = Duration::from_secs(600);
    for (error, is_known) in [
        (OwnerError::Changed, true),
        (
            OwnerError::Failed {
                program: program(),
                code: Some(2),
                last_words: LastWords::NotKept,
            },
            false,
        ),
        (
            OwnerError::TooSlow {
                program: program(),
                limit,
            },
            false,
        ),
        (
            OwnerError::Lost {
                program: program(),
                cause: "no answer".into(),
            },
            false,
        ),
        (
            OwnerError::NotStarted {
                program: program(),
                cause: "no memory".into(),
            },
            true,
        ),
    ] {
        let unfinished = explain(error);
        let freed = if is_known {
            Size::Exact(0)
        } else {
            Size::Unknown
        };
        assert_eq!(unfinished.freed, freed, "{unfinished:?}");
        assert_ne!(unfinished.outcome, Outcome::Removed);
    }
}
