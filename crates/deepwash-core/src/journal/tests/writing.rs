use std::fs;

use serde_json::Value;

use super::fixtures::{Sandbox, make_folder_item, make_image_item};
use crate::journal::{Journal, JournalError, Outcome};
use crate::model::Size;

fn parse_lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn each_line_is_in_the_file_as_soon_as_the_call_returns() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let item = make_folder_item("a", &sandbox.path("target"));
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();

    journal.begin(&item).unwrap();
    let begun = parse_lines(&sandbox.read_journal());
    journal
        .end(&item, &Outcome::Removed, Size::Exact(42))
        .unwrap();
    let ended = parse_lines(&sandbox.read_journal());

    assert_eq!(begun.len(), 1);
    assert_eq!(begun[0]["version"], 1);
    assert_eq!(begun[0]["phase"], "begin");
    assert_eq!(begun[0]["tool"], "purge");
    assert_eq!(begun[0]["kind"], "path");
    assert_eq!(begun[0]["method"], "delete");
    assert_eq!(begun[0]["target"], sandbox.path("target").to_str().unwrap());
    assert!(begun[0]["time"].as_u64().unwrap() > 1_700_000_000_000);
    assert!(begun[0].get("outcome").is_none());
    assert_eq!(ended[1]["phase"], "end");
    assert_eq!(ended[1]["outcome"], "removed");
    assert_eq!(ended[1]["bytes"], 42);
    assert_eq!(ended[1]["run"], ended[0]["run"]);
}

#[test]
fn a_container_object_is_recorded_with_its_engine_and_references() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();

    journal.begin(&make_image_item("image")).unwrap();

    let lines = parse_lines(&sandbox.read_journal());
    assert_eq!(lines[0]["tool"], "docker");
    assert_eq!(lines[0]["kind"], "image");
    assert_eq!(lines[0]["target"], "sha256:abc");
    assert_eq!(lines[0]["engine"], "local");
    assert_eq!(lines[0]["references"][0], "app:latest");
    assert_eq!(lines[0]["method"], "remove");
}

#[test]
fn disabled_journal_writes_nothing() {
    let sandbox = Sandbox::new();
    let item = make_folder_item("a", &sandbox.path("target"));
    let mut journal = Journal::disabled();

    journal.begin(&item).unwrap();
    journal
        .end(&item, &Outcome::Removed, Size::Exact(1))
        .unwrap();

    assert!(!sandbox.dirs.state.exists());
}

#[test]
fn unwritable_state_folder_fails_to_open() {
    let mut sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    fs::write(sandbox.path("file"), "").unwrap();
    sandbox.dirs.state = sandbox.path("file").join("state");

    let result = Journal::open(&sandbox.dirs, &run_lock);

    assert!(
        matches!(&result, Err(JournalError::NotWritable { file, .. }) if *file == sandbox.dirs.state),
        "{result:?}"
    );
}

#[cfg(unix)]
#[test]
fn an_older_file_that_cannot_be_opened_is_named_in_the_error() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    sandbox.append_raw("");
    let older_file = sandbox.dirs.state.join("journal.1.jsonl");
    fs::write(&older_file, "").unwrap();
    fs::set_permissions(&older_file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&older_file).is_ok() {
        return;
    }

    let result = Journal::open(&sandbox.dirs, &run_lock);

    assert!(
        matches!(&result, Err(JournalError::NotWritable { file, .. }) if *file == older_file),
        "{result:?}"
    );
}

#[test]
fn a_write_error_is_returned_to_the_caller() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let item = make_folder_item("a", &sandbox.path("target"));
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    sandbox.replace_journal_by_a_folder();

    assert!(journal.begin(&item).is_err());
    assert!(
        journal
            .end(&item, &Outcome::Removed, Size::Exact(1))
            .is_err()
    );
}

#[cfg(unix)]
#[test]
fn journal_is_private() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let older_file = sandbox.dirs.state.join("journal.1.jsonl");
    sandbox.append_raw("");
    fs::write(&older_file, "").unwrap();
    let widen = |path: &std::path::Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    widen(&sandbox.dirs.state, 0o755);
    widen(&sandbox.journal_file(), 0o644);
    widen(&older_file, 0o644);

    Journal::open(&sandbox.dirs, &run_lock).unwrap();

    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&sandbox.dirs.state), 0o700);
    assert_eq!(mode(&sandbox.journal_file()), 0o600);
    assert_eq!(mode(&older_file), 0o600);
}

#[test]
fn only_a_size_that_is_not_exact_adds_its_certainty_to_the_line() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let item = make_image_item("image");
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    for freed in [Size::Exact(1), Size::Estimated(2), Size::Unknown] {
        journal.end(&item, &Outcome::Removed, freed).unwrap();
    }
    let lines = parse_lines(&sandbox.read_journal());
    assert_eq!(lines[0]["bytes"], 1);
    assert!(lines[0].get("certainty").is_none());
    assert_eq!(lines[1]["bytes"], 2);
    assert_eq!(lines[1]["certainty"], "estimated");
    assert!(lines[2].get("bytes").is_none());
    assert_eq!(lines[2]["certainty"], "unknown");
}
