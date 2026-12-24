use std::fs;

use super::fixtures::Workshop;
use crate::exec::apply::path_items::explain;
use crate::exec::{ApplyEvent, RemovalError};
use crate::journal::Outcome;
use crate::model::{Item, Method, Selection, Size};
use crate::platform::metadata;
use crate::safety::Refusal;
use crate::safety::tests::fixtures::with_method;

#[test]
fn removes_ticked_and_keeps_siblings() {
    let workshop = Workshop::with_projects(&["first", "second", "unticked"]);
    let mut selection = Selection::default();
    selection.toggle(&workshop.plan, "first").unwrap();
    selection.toggle(&workshop.plan, "second").unwrap();

    let applied = workshop.apply_selection(&selection, None, |_| {});

    assert!(!workshop.target("first").exists());
    assert!(!workshop.target("second").exists());
    assert!(workshop.target("unticked").join("debug/app").exists());
    for name in ["first", "second", "unticked"] {
        let source = format!("projects/{name}/src/main.rs");
        assert!(workshop.home.path(&source).exists());
    }
    assert_eq!(applied.report.removed, 2);
    assert_eq!(applied.outcomes.len(), 2);
    assert!(!applied.report.cancelled);
}

#[test]
fn an_empty_selection_removes_nothing() {
    let workshop = Workshop::with_projects(&["app"]);
    let applied = workshop.apply_selection(&Selection::default(), None, |_| {});
    assert!(workshop.target("app").exists());
    assert!(applied.events.is_empty());
}

#[test]
fn each_item_is_announced_then_reported() {
    let workshop = Workshop::with_projects(&["app"]);
    let applied = workshop.apply_everything();
    assert!(matches!(
        applied.events.as_slice(),
        [
            ApplyEvent::Started(started),
            ApplyEvent::Finished { id, outcome: Outcome::Removed, freed },
        ] if started == "app" && id == "app" && *freed == applied.report.freed
    ));
}

#[test]
fn rebuilt_project_is_skipped_and_the_rest_continues() {
    let workshop = Workshop::with_projects(&["first", "rebuilt", "last"]);
    let rebuilt = workshop.target("rebuilt");
    fs::rename(&rebuilt, rebuilt.with_file_name("old")).unwrap();
    fs::create_dir(&rebuilt).unwrap();
    fs::write(rebuilt.join("fresh"), "").unwrap();

    let applied = workshop.apply_everything();

    assert!(
        applied
            .explain_skip("rebuilt")
            .contains("no longer what the scan found")
    );
    assert!(rebuilt.join("fresh").exists());
    assert_eq!(*applied.outcome("first"), Outcome::Removed);
    assert_eq!(*applied.outcome("last"), Outcome::Removed);
    assert_eq!((applied.report.removed, applied.report.skipped), (2, 1));
}

#[test]
fn an_item_that_holds_a_protected_name_deep_inside_stays_whole() {
    let mut workshop = Workshop::new();
    let target = workshop.add_project("app");
    workshop
        .home
        .create_file("projects/app/target/a/b/c/.ssh/id");
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip("app").contains(".ssh"));
    assert!(target.join("debug/app").exists());
    assert!(target.join("a/b/c/.ssh/id").exists());
}

#[cfg(unix)]
#[test]
fn one_failure_does_not_stop_others() {
    use std::os::unix::fs::PermissionsExt;

    if rustix::process::geteuid().is_root() {
        return;
    }
    let workshop = Workshop::with_projects(&["first", "stuck", "last"]);
    let parent = workshop.home.path("projects/stuck");
    let set_mode = |mode| fs::set_permissions(&parent, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o555);
    let applied = workshop.apply_everything();
    set_mode(0o755);
    assert!(applied.explain_failure("stuck").contains("was left whole"));
    assert!(workshop.target("stuck").join("debug/app").exists());
    assert_eq!((applied.report.removed, applied.report.failed), (2, 1));
}

#[cfg(windows)]
#[test]
fn one_failure_does_not_stop_others() {
    use std::os::windows::fs::OpenOptionsExt;

    let workshop = Workshop::with_projects(&["first", "stuck", "last"]);
    let used_file = workshop.target("stuck").join("debug").join("app");
    let _used = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&used_file)
        .unwrap();
    let applied = workshop.apply_everything();
    assert!(
        applied
            .explain_failure("stuck")
            .contains("cannot be removed")
    );
    assert_eq!((applied.report.removed, applied.report.failed), (2, 1));
}

#[test]
fn the_trash_is_refused_and_the_item_stays() {
    let mut workshop = Workshop::new();
    let target = workshop.add_project("app");
    let item = workshop.plan.items.remove(0);
    workshop.add_item(with_method(item, Method::Trash));
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip("app").contains("trash"));
    assert_eq!(applied.report.trashed, 0);
    assert!(target.join("debug/app").exists());
}

#[test]
fn bytes_are_measured_again_and_not_copied_from_the_plan() {
    let mut workshop = Workshop::new();
    let target = workshop.add_project("app");
    let planned = workshop.plan.items.remove(0);
    workshop.add_item(Item {
        size: Size::Exact(999_999_999),
        ..planned
    });
    let expected: u64 = [&target, &target.join("debug"), &target.join("debug/app")]
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .iter()
        .sum();
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.freed.known_bytes(), expected);
}

#[test]
fn the_folder_that_stays_is_not_counted_as_removed() {
    let mut workshop = Workshop::new();
    let target = workshop.add_project("app");
    let item = workshop.plan.items.remove(0);
    workshop.add_item(with_method(item, Method::EmptyContents));
    let expected: u64 = [&target.join("debug"), &target.join("debug/app")]
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .iter()
        .sum();
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    assert_eq!(applied.report.freed.known_bytes(), expected);
}

#[test]
fn a_refusal_is_a_skip_and_a_partial_removal_is_a_failure() {
    let item = || "/work/app/target".into();
    let source = || std::io::Error::other("busy");
    let refused = explain(Refusal::Replaced { path: item() }.into());
    assert!(matches!(refused.outcome, Outcome::Skipped(_)));
    assert_eq!(refused.freed, Size::Exact(0));
    let untouched = explain(RemovalError::NotRemoved {
        item: item(),
        place: item(),
        source: source(),
    });
    assert!(
        matches!(untouched.outcome, Outcome::Failed(reason) if reason.contains("was left whole"))
    );
    assert_eq!(untouched.freed, Size::Exact(0));
    let partial = explain(RemovalError::PartlyRemoved {
        item: item(),
        place: "/work/app/target/debug".into(),
        source: source(),
    });
    assert!(matches!(partial.outcome, Outcome::Failed(reason) if reason.contains("part of")));
    assert_eq!(partial.freed, Size::Unknown);
}
