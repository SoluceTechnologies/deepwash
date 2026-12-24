use std::fs::OpenOptions;

use super::fixtures::{Sandbox, make_image_item};
use crate::journal::{Journal, Outcome};
use crate::model::Size;

const NEARLY_FULL: u64 = 9_999_990;

fn fill_journal(sandbox: &Sandbox) {
    OpenOptions::new()
        .write(true)
        .open(sandbox.journal_file())
        .unwrap()
        .set_len(NEARLY_FULL)
        .unwrap();
}

#[test]
fn rotates_at_10_mb_keeping_5() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();

    for number in 0..7 {
        journal
            .begin(&make_image_item(&number.to_string()))
            .unwrap();
        fill_journal(&sandbox);
    }

    let mut names: Vec<_> = std::fs::read_dir(&sandbox.dirs.state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "journal.1.jsonl",
            "journal.2.jsonl",
            "journal.3.jsonl",
            "journal.4.jsonl",
            "journal.jsonl",
            "run.lock",
        ]
    );
    let history = sandbox.history();
    assert_eq!(history.runs[0].items.len(), 5);
    assert_eq!(history.runs[0].items[0].id, "2");
}

#[test]
fn a_run_that_spans_two_files_is_one_run() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let item = make_image_item("a");
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    journal.begin(&item).unwrap();
    fill_journal(&sandbox);

    journal
        .end(&item, &Outcome::Removed, Size::Exact(3))
        .unwrap();

    assert!(sandbox.dirs.state.join("journal.1.jsonl").exists());
    let history = sandbox.history();
    assert_eq!(history.runs.len(), 1);
    assert_eq!(history.runs[0].items.len(), 1);
    assert_eq!(history.runs[0].items[0].outcome, Some(Outcome::Removed));
}
