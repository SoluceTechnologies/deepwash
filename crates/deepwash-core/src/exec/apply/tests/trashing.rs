use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::fixtures::Workshop;
use crate::exec::Trash;
use crate::exec::removal::race::{Step, interfere};
use crate::journal::{Outcome, history};
use crate::model::{Item, Method, Size};
use crate::safety::tests::fixtures::with_method;
use crate::safety::{Guard, SecondLook};

const TRASH: &str = ".local/share/Trash";

fn add(workshop: &mut Workshop, id: &str, path: &Path, method: Method) {
    workshop.add_folder(id, path);
    let item = workshop.plan.items.pop().unwrap();
    workshop.add_item(with_method(item, method));
}

fn add_installer(workshop: &mut Workshop) -> PathBuf {
    let file = workshop.home.create_large_file("Downloads/old/setup.pkg");
    add(workshop, "installer", &file, Method::Trash);
    file
}

fn assert_it_waits_in_the_trash(workshop: &Workshop, file: &Path) -> PathBuf {
    let waiting = workshop.home.path(TRASH).join("files/setup.pkg");
    assert!(!file.exists());
    assert_eq!(fs::read(&waiting).unwrap().len(), 10_000);
    let note = workshop.home.path(TRASH).join("info/setup.pkg.trashinfo");
    assert!(note.exists());
    waiting
}

#[test]
fn a_trashed_item_frees_nothing_and_says_what_waits() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let file = add_installer(&mut workshop);
    let applied = workshop.apply_everything();
    assert_eq!(
        applied.outcomes["installer"],
        (Outcome::Trashed, Size::Exact(0))
    );
    let report = &applied.report;
    assert_eq!((report.removed, report.trashed), (1, 1));
    assert!(matches!(report.in_trash, Size::Exact(10_000..)));
    assert_eq!(report.freed, applied.outcomes["app"].1);
    assert_it_waits_in_the_trash(&workshop, &file);
}

#[test]
fn the_journal_says_trashed() {
    let mut workshop = Workshop::new();
    let file = add_installer(&mut workshop);
    let applied = workshop.apply_everything();
    let waiting = assert_it_waits_in_the_trash(&workshop, &file);
    assert_eq!(
        applied.report.in_trash_at,
        waiting.ancestors().nth(2).map(Into::into)
    );
    let journal = workshop.read_journal();
    let end = journal.lines().last().unwrap();
    assert!(end.contains("\"outcome\":\"trashed\",\"bytes\":0"), "{end}");
    let history = history(&workshop.home.dirs).unwrap();
    let item = &history.runs[0].items[0];
    assert_eq!(item.outcome, Some(Outcome::Trashed));
    assert_eq!(item.freed, Size::Exact(0));
}

struct JournalAtArrival {
    journal_file: PathBuf,
    panics: bool,
}

impl Guard for JournalAtArrival {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }

    fn look_where_it_arrived(&self, _item: &Item, place: &Path) -> SecondLook {
        assert!(place.exists());
        let journal = fs::read_to_string(&self.journal_file).unwrap();
        let last = journal.lines().last().unwrap();
        assert!(last.contains("\"outcome\":\"trashed\""), "{last}");
        assert!(!self.panics, "a second look that fails");
        SecondLook::Changed
    }
}

struct WatcherOfPatches;

impl Guard for WatcherOfPatches {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }

    fn list_beginnings_of_only_copies(&self, _item: &Item) -> Vec<String> {
        vec!["patch".into()]
    }

    fn look_where_it_arrived(&self, _item: &Item, _place: &Path) -> SecondLook {
        SecondLook::Changed
    }
}

#[test]
fn what_may_be_the_only_copy_keeps_its_folder_out_of_the_trash() {
    for (name, is_sent) in [("Patch1700", false), ("repository", true)] {
        let mut workshop = Workshop::new();
        let file = workshop.home.create_file(&format!("caches/hooks/{name}"));
        let folder = workshop.home.path("caches/hooks");
        add(&mut workshop, "hooks", &folder, Method::Trash);
        workshop.guard_with(WatcherOfPatches);
        let applied = workshop.apply_everything();
        assert_eq!(file.exists(), !is_sent);
        assert_eq!(
            applied.report.changed_on_the_way.len(),
            usize::from(is_sent)
        );
        if is_sent {
            assert_eq!(*applied.outcome("hooks"), Outcome::Trashed);
        } else {
            let reason = applied.explain_skip("hooks");
            assert!(reason.contains("which may exist nowhere else"), "{reason}");
        }
    }
}

#[test]
fn the_last_line_is_written_before_the_second_look() {
    for panics in [false, true] {
        let mut workshop = Workshop::new();
        add_installer(&mut workshop);
        let journal_file = workshop.journal_file();
        workshop.guard_with(JournalAtArrival {
            journal_file,
            panics,
        });
        let applied = workshop.apply_everything();
        assert_eq!(*applied.outcome("installer"), Outcome::Trashed);
        let report = applied.report;
        let (told, other) = if panics {
            (report.not_looked_at_again, report.changed_on_the_way)
        } else {
            (report.changed_on_the_way, report.not_looked_at_again)
        };
        assert_eq!((told.len(), other.len()), (1, 0));
    }
}

#[test]
fn what_waits_for_a_trashed_item_goes_after_it() {
    let mut workshop = Workshop::new();
    let file = add_installer(&mut workshop);
    let target = workshop.add_project("app");
    workshop.plan.items[1].blocked_by = vec!["installer".into()];
    let applied = workshop.apply_everything();
    assert_it_waits_in_the_trash(&workshop, &file);
    assert_eq!(applied.list_started(), ["installer", "app"]);
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert!(!target.exists());
    let mut workshop = Workshop::new();
    add_installer(&mut workshop);
    let target = workshop.add_project("app");
    workshop.plan.items[1].blocked_by = vec!["installer".into()];
    workshop.trash = Trash::closed();
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip("app").contains("must go first"));
    assert!(target.exists());
}

#[test]
fn a_protected_name_inside_keeps_the_whole_item_out_of_the_trash() {
    let mut workshop = Workshop::new();
    let key = workshop.home.create_file("projects/old/deep/er/.ssh/id");
    let folder = workshop.home.path("projects/old");
    add(&mut workshop, "old", &folder, Method::Trash);
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip("old").contains(".ssh"));
    assert!(key.exists());
}

#[test]
fn a_file_swapped_after_every_check_of_the_gate_stays() {
    for step in [Step::OpeningItem, Step::ComparingAgain, Step::MovingToTrash] {
        let mut workshop = Workshop::new();
        let file = add_installer(&mut workshop);
        let letter = workshop.home.create_file("Downloads/letter");
        let (file_too, letter_too) = (file.clone(), letter.clone());
        let mut is_done = false;
        let change = move |reached| {
            if reached == step && !is_done {
                is_done = true;
                fs::rename(&letter_too, &file_too).unwrap();
            }
        };
        let (applied, _) = interfere(change, || workshop.apply_everything());
        let reason = applied.explain_skip("installer");
        assert!(reason.contains("no longer what the scan found"), "{reason}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "content");
        assert!(!workshop.home.path(TRASH).join("files/setup.pkg").exists());
    }
}

#[test]
fn a_trash_that_fills_in_a_run_is_not_emptied_by_the_same_run() {
    for (place, method) in [
        (TRASH, Method::Delete),
        (TRASH, Method::EmptyContents),
        (".local/share/Trash/files", Method::Delete),
    ] {
        let mut workshop = Workshop::new();
        let file = add_installer(&mut workshop);
        let old = workshop.home.create_file(".local/share/Trash/files/letter");
        for folder in ["", "files"] {
            let folder = workshop.home.path(TRASH).join(folder);
            fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
        }
        let folder = workshop.home.path(place);
        add(&mut workshop, "trash", &folder, method);
        let applied = workshop.apply_everything();
        let reason = applied.explain_skip("trash");
        assert!(reason.contains("in a run of its own"), "{reason}");
        assert!(old.exists());
        let trashed = workshop.home.path(TRASH).join("files/setup.pkg");
        assert!(!file.exists() && trashed.exists());
        workshop.plan.items.retain(|item: &Item| item.id == "trash");
        let applied = workshop.apply_everything();
        assert_eq!(*applied.outcome("trash"), Outcome::Removed);
        assert!(!old.exists());
    }
}
