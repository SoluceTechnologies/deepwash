use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use super::fixtures::Workshop;
use crate::exec::apply::gone::Gone;
use crate::exec::apply::recorder::Recorder;
use crate::journal::{Journal, Outcome, history};
use crate::model::{Item, Method, Size, Target};
use crate::run_lock::lock;
use crate::safety::Guard;
use crate::safety::tests::fixtures::with_method;

fn replace_by_a_folder(file: &Path) {
    while !file.is_dir() {
        let _ = fs::remove_file(file);
        let _ = fs::create_dir(file);
    }
}

#[derive(Clone)]
struct JournalReader {
    journal_file: PathBuf,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Guard for JournalReader {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        let Target::Path { path, .. } = &item.target else {
            return Err("a path was expected".into());
        };
        assert!(path.exists());
        let journal = fs::read_to_string(&self.journal_file).unwrap();
        self.seen.lock().unwrap().push(journal);
        Ok(())
    }
}

struct JournalBreaker(PathBuf);

impl Guard for JournalBreaker {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        replace_by_a_folder(&self.0);
        Ok(())
    }
}

#[test]
fn journal_has_begin_before_removal() {
    let workshop = Workshop::with_projects(&["first", "second"]);
    let applied = workshop.apply(None, |workshop| {
        replace_by_a_folder(&workshop.journal_file());
    });
    for name in ["first", "second"] {
        assert!(applied.explain_failure(name).contains("--no-journal"));
        assert!(workshop.target(name).join("debug/app").exists());
    }
    assert_eq!(applied.report.failed, 2);
    assert_eq!(applied.report.freed, Size::Exact(0));
}

#[test]
fn what_goes_to_the_trash_is_never_told_to_go_without_a_journal() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let item = workshop.plan.items.remove(0);
    workshop.add_item(with_method(item, Method::Trash));
    let applied = workshop.apply(None, |workshop| {
        replace_by_a_folder(&workshop.journal_file());
    });
    let reason = applied.explain_failure("app");
    assert!(reason.starts_with("nothing was moved"), "{reason}");
    assert!(reason.contains("free some space first"), "{reason}");
    assert!(!reason.contains("--no-journal"), "{reason}");
    assert!(workshop.target("app").join("debug/app").exists());
}

#[test]
fn the_first_line_is_on_disk_while_the_item_still_exists() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let reader = JournalReader {
        journal_file: workshop.journal_file(),
        seen: Arc::default(),
    };
    workshop.guard_with(reader.clone());
    workshop.apply_everything();
    let seen = reader.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].lines().count(), 1);
    assert!(seen[0].contains("\"begin\""));
    assert_eq!(workshop.read_journal().lines().count(), 2);
}

#[test]
fn the_journal_keeps_the_outcome_and_the_bytes_of_every_started_item() {
    let workshop = Workshop::with_projects(&["first", "second"]);
    let gone = workshop.target("second");
    fs::rename(&gone, gone.with_file_name("moved")).unwrap();
    let applied = workshop.apply_everything();
    let runs = history(&workshop.home.dirs).unwrap().runs;
    assert_eq!(runs.len(), 1);
    for record in &runs[0].items {
        let (outcome, freed) = &applied.outcomes[&record.id];
        assert_eq!(record.outcome.as_ref(), Some(outcome));
        assert_eq!(record.freed, *freed);
    }
    assert_eq!(runs[0].items.len(), 2);
    assert!(matches!(applied.outcome("second"), Outcome::Skipped(_)));
}

#[test]
fn nothing_more_is_started_once_an_end_cannot_be_written() {
    let mut workshop = Workshop::new();
    let names: Vec<String> = (0..40).map(|index| format!("app-{index}")).collect();
    for name in &names {
        workshop.add_project(name);
    }
    workshop.guard_with(JournalBreaker(workshop.journal_file()));

    let applied = workshop.apply_everything();

    assert!(applied.report.removed >= 1);
    assert!(applied.report.freed.known_bytes() > 0);
    assert_eq!(applied.report.removed + applied.report.failed, 40);
    for name in &names {
        if *applied.outcome(name) == Outcome::Removed {
            assert!(!workshop.target(name).exists());
        } else {
            assert!(applied.explain_failure(name).contains("--no-journal"));
            assert!(workshop.target(name).join("debug/app").exists());
        }
    }
    let last = names.last().unwrap();
    assert!(!applied.list_started().contains(&last.as_str()));
    assert!(applied.report.journal_failure.unwrap().contains("journal"));
}

#[test]
fn a_lost_end_stops_the_run_even_when_the_journal_works_again() {
    let workshop = Workshop::with_projects(&["first", "second"]);
    let run_lock = lock(&workshop.home.dirs).unwrap();
    let mut journal = Journal::open(&workshop.home.dirs, &run_lock).unwrap();
    let journal_file = workshop.journal_file();
    let (sender, _receiver) = mpsc::channel();
    let recorder = Recorder::new(
        &workshop.plan,
        &mut journal,
        false,
        &workshop.cancel,
        sender,
    );

    recorder.process(&workshop.plan.items[0], || {
        replace_by_a_folder(&journal_file);
        Ok(Gone::ForGood(Size::Exact(1)))
    });
    fs::remove_dir(&journal_file).unwrap();
    let mut was_started = false;
    recorder.process(&workshop.plan.items[1], || {
        was_started = true;
        Ok(Gone::ForGood(Size::Exact(1)))
    });
    assert!(!was_started);

    let report = recorder.conclude(None, None);
    assert_eq!((report.removed, report.failed), (1, 1));
    assert!(!journal_file.exists());
}

#[test]
fn a_first_line_that_cannot_be_written_turns_off_a_journal_that_may_be_lost() {
    let mut workshop = Workshop::with_projects(&["first", "second"]);
    workshop.goes_on_without_journal = true;
    let applied = workshop.apply(None, |workshop| {
        replace_by_a_folder(&workshop.journal_file());
    });
    for name in ["first", "second"] {
        assert_eq!(*applied.outcome(name), Outcome::Removed);
        assert!(!workshop.target(name).exists());
    }
    assert_eq!(applied.report.journal_failure, None);
    let reason = applied.report.journal_turned_off.unwrap();
    assert!(reason.contains("journal"), "{reason}");
}

#[test]
fn a_last_line_that_cannot_be_written_turns_off_a_journal_that_may_be_lost() {
    let workshop = Workshop::with_projects(&["first", "second"]);
    let run_lock = lock(&workshop.home.dirs).unwrap();
    let mut journal = Journal::open(&workshop.home.dirs, &run_lock).unwrap();
    let journal_file = workshop.journal_file();
    let aside = journal_file.with_file_name("aside");
    let (sender, _receiver) = mpsc::channel();
    let recorder = Recorder::new(&workshop.plan, &mut journal, true, &workshop.cancel, sender);
    recorder.process(&workshop.plan.items[0], || {
        fs::rename(&journal_file, &aside).unwrap();
        fs::create_dir(&journal_file).unwrap();
        Ok(Gone::ForGood(Size::Exact(1)))
    });
    fs::remove_dir(&journal_file).unwrap();
    fs::rename(&aside, &journal_file).unwrap();
    recorder.process(&workshop.plan.items[1], || {
        Ok(Gone::ForGood(Size::Exact(1)))
    });

    let report = recorder.conclude(None, None);
    assert_eq!((report.removed, report.failed), (2, 0));
    assert_eq!(report.journal_failure, None);
    assert!(report.journal_turned_off.is_some());
    let runs = history(&workshop.home.dirs).unwrap().runs;
    let recorded = runs[0]
        .items
        .iter()
        .map(|item| (item.id.as_str(), &item.outcome));
    assert_eq!(recorded.collect::<Vec<_>>(), [("first", &None)]);
}

#[test]
fn a_journal_turned_off_by_a_first_line_stays_off_when_it_works_again() {
    let workshop = Workshop::with_projects(&["first", "second"]);
    let run_lock = lock(&workshop.home.dirs).unwrap();
    let mut journal = Journal::open(&workshop.home.dirs, &run_lock).unwrap();
    let journal_file = workshop.journal_file();
    replace_by_a_folder(&journal_file);
    let (sender, _receiver) = mpsc::channel();
    let recorder = Recorder::new(&workshop.plan, &mut journal, true, &workshop.cancel, sender);
    recorder.process(&workshop.plan.items[0], || {
        fs::remove_dir(&journal_file).unwrap();
        Ok(Gone::ForGood(Size::Exact(1)))
    });
    recorder.process(&workshop.plan.items[1], || {
        Ok(Gone::ForGood(Size::Exact(1)))
    });

    let report = recorder.conclude(None, None);
    assert_eq!((report.removed, report.failed), (2, 0));
    assert!(report.journal_turned_off.is_some());
    assert!(!journal_file.exists());
}

#[test]
fn a_journal_that_works_is_written_even_when_it_may_be_lost() {
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.goes_on_without_journal = true;
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.journal_turned_off, None);
    assert_eq!(workshop.read_journal().lines().count(), 2);
}
