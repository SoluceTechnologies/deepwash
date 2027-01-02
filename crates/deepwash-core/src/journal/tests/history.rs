use super::fixtures::{Sandbox, make_folder_item, make_image_item};
use crate::journal::{Journal, Outcome};
use crate::model::{Size, Tool};

#[test]
fn missing_journal_has_no_runs() {
    let sandbox = Sandbox::new();

    let history = sandbox.history();

    assert!(history.runs.is_empty());
    assert_eq!(history.unreadable_lines, 0);
}

#[test]
fn begin_without_end_is_interrupted_in_history() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let done = make_folder_item("done", &sandbox.path("done"));
    let cut = make_folder_item("cut", &sandbox.path("cut"));
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    journal.begin(&done).unwrap();
    journal
        .end(&done, &Outcome::Removed, Size::Exact(5))
        .unwrap();
    journal.begin(&cut).unwrap();

    let history = sandbox.history();

    let items = &history.runs[0].items;
    assert_eq!(items.len(), 2);
    assert!(!items[0].is_interrupted());
    assert_eq!(items[0].outcome, Some(Outcome::Removed));
    assert_eq!(items[0].freed, Size::Exact(5));
    assert_eq!(items[0].path, Some(sandbox.path("done")));
    assert!(items[1].is_interrupted());
    assert_eq!(items[1].freed, Size::Unknown);
    assert_eq!(items[1].path, Some(sandbox.path("cut")));
}

#[test]
fn every_outcome_is_read_back() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let outcomes = [
        Outcome::Removed,
        Outcome::Trashed,
        Outcome::Skipped("in use".to_string()),
        Outcome::Failed("denied\nby the system".to_string()),
    ];
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    for (index, outcome) in outcomes.iter().enumerate() {
        let item = make_image_item(&index.to_string());
        journal.begin(&item).unwrap();
        journal.end(&item, outcome, Size::Exact(0)).unwrap();
    }

    let history = sandbox.history();

    let read: Vec<_> = history.runs[0]
        .items
        .iter()
        .map(|item| item.outcome.clone().unwrap())
        .collect();
    assert_eq!(read, outcomes);
    assert_eq!(history.runs[0].items[0].path, None);
    assert_eq!(history.runs[0].items[0].target, "sha256:abc");
}

#[test]
fn runs_are_listed_newest_first() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    for id in ["older", "newer"] {
        let item = make_image_item(id);
        Journal::open(&sandbox.dirs, &run_lock)
            .unwrap()
            .begin(&item)
            .unwrap();
    }

    let history = sandbox.history();

    let ids: Vec<_> = history
        .runs
        .iter()
        .map(|run| run.items[0].id.as_str())
        .collect();
    assert_eq!(ids, ["newer", "older"]);
    assert_ne!(history.runs[0].run, history.runs[1].run);
}

#[test]
fn history_skips_a_corrupt_line() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    sandbox.append_raw("not json\n{\"version\":9}\n\n");
    let item = make_image_item("a");
    Journal::open(&sandbox.dirs, &run_lock)
        .unwrap()
        .begin(&item)
        .unwrap();

    let history = sandbox.history();

    assert_eq!(history.unreadable_lines, 2);
    assert_eq!(history.runs.len(), 1);
}

#[test]
fn a_line_cut_by_a_crash_does_not_swallow_the_next_one() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    sandbox.append_raw("{\"version\":1,\"ti");
    let item = make_image_item("a");
    Journal::open(&sandbox.dirs, &run_lock)
        .unwrap()
        .begin(&item)
        .unwrap();

    let history = sandbox.history();

    assert_eq!(history.unreadable_lines, 1);
    assert_eq!(history.runs[0].items[0].id, "a");
}

#[cfg(any(unix, windows))]
#[test]
fn a_path_that_is_not_unicode_is_kept_without_loss() {
    #[cfg(unix)]
    let name: std::ffi::OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'a', 0xff]);
    #[cfg(windows)]
    let name: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xd800]);
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let path = sandbox.path("parent").join(name);
    let item = make_folder_item("a", &path);
    Journal::open(&sandbox.dirs, &run_lock)
        .unwrap()
        .begin(&item)
        .unwrap();

    let history = sandbox.history();

    assert_eq!(history.runs[0].items[0].path, Some(path));
    assert!(sandbox.read_journal().contains("\"target_raw\""));
}

#[test]
fn every_certainty_is_read_back() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let freed = [
        Size::Exact(1),
        Size::AtLeast(2),
        Size::Estimated(3),
        Size::Unknown,
    ];
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    for (index, freed) in freed.iter().enumerate() {
        let item = make_image_item(&index.to_string());
        journal.begin(&item).unwrap();
        journal.end(&item, &Outcome::Removed, *freed).unwrap();
    }
    let items = &sandbox.history().runs[0].items;
    let found: Vec<Size> = items.iter().map(|item| item.freed).collect();
    assert_eq!(found, freed);
}

#[test]
fn a_line_with_a_field_of_another_version_is_read() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    journal.begin(&make_image_item("image")).unwrap();
    let older = sandbox
        .read_journal()
        .replace("{\"version\"", "{\"method\":\"remove\",\"version\"");
    sandbox.append_raw(&older);
    assert_eq!(sandbox.read_journal().matches("method").count(), 1);
    assert_eq!(sandbox.history().unreadable_lines, 0);
}

#[test]
fn an_outcome_of_a_later_version_is_an_unreadable_line_and_the_item_is_not_finished() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let item = make_folder_item("a", &sandbox.path("a"));
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    journal.begin(&item).unwrap();
    let begin = sandbox.read_journal();
    journal
        .end(&item, &Outcome::Trashed, Size::Estimated(7))
        .unwrap();
    assert_eq!(sandbox.history().runs[0].items[0].freed, Size::Exact(0));
    let end = sandbox.read_journal().replacen(&begin, "", 1);
    assert!(end.contains("\"outcome\":\"trashed\""), "{end}");
    let other = Sandbox::new();
    other.append_raw(&format!("{begin}{}", end.replace("trashed", "archived")));
    let history = other.history();
    assert_eq!(history.unreadable_lines, 1);
    assert!(history.runs[0].items[0].is_interrupted());
}

#[test]
fn the_rule_of_a_cache_is_read_back_and_an_older_line_has_none() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let folder = make_folder_item("folder", &sandbox.path("folder"));
    let mut cache = make_folder_item("cache", &sandbox.path("cache"));
    cache.tool = Tool::Clean;
    cache.details = vec![("Rule".into(), "made-up".into())];
    let mut other = make_folder_item("other", &sandbox.path("other"));
    other.details.clone_from(&cache.details);
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    for item in [&folder, &cache, &other] {
        journal.begin(item).unwrap();
        journal
            .end(item, &Outcome::Removed, Size::Exact(1))
            .unwrap();
    }
    let lines = std::fs::read_to_string(sandbox.dirs.state.join("journal.jsonl")).unwrap();
    assert_eq!(lines.matches("\"rule\"").count(), 2, "{lines}");

    let history = sandbox.history();

    assert_eq!(history.unreadable_lines, 0);
    let items = history.runs[0].items.iter();
    let rules: Vec<_> = items.map(|item| item.rule.as_deref()).collect();
    assert_eq!(rules, [None, Some("made-up"), None]);
}
