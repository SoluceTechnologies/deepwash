use std::sync::mpsc;

use super::fixtures::Workshop;
use crate::exec::apply::gone::Gone;
use crate::exec::apply::recorder::Recorder;
use crate::exec::{ApplyEvent, Report, Trash};
use crate::journal::{Journal, Outcome, history};
use crate::model::{Method, Size, Target};
use crate::platform::metadata;
use crate::run_lock::lock;

fn plan_with(chosen: Method) -> Workshop {
    let mut workshop = Workshop::with_projects(&["app"]);
    if let Target::Path { method, .. } = &mut workshop.plan.items[0].target {
        *method = chosen;
    }
    workshop
}

#[test]
fn a_trash_that_takes_nothing_leaves_the_item_and_nothing_is_removed_instead() {
    let mut workshop = plan_with(Method::Trash);
    workshop.trash = Trash::closed();
    let applied = workshop.apply_everything();
    let reason = applied.explain_skip("app");
    assert!(reason.contains("cannot go to the Trash"), "{reason}");
    assert!(workshop.target("app").join("debug/app").exists());
    let expected = Report {
        skipped: 1,
        free_space_gain: applied.report.free_space_gain,
        ..Report::default()
    };
    assert_eq!(applied.report, expected);
}

#[test]
fn an_emptied_folder_counts_as_removed_with_the_size_of_its_contents() {
    let workshop = plan_with(Method::EmptyContents);
    let target = workshop.target("app");
    let expected: u64 = [&target.join("debug"), &target.join("debug/app")]
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .iter()
        .sum();
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert_eq!(applied.report.removed, 1);
    assert_eq!(applied.report.freed.known_bytes(), expected);
    assert!(target.exists());
    assert!(!target.join("debug").exists());
}

#[test]
fn what_is_moved_to_the_trash_frees_nothing() {
    let mut report = Report::default();
    report.count(&Outcome::Removed, Size::Exact(5));
    report.count(&Outcome::Trashed, Size::Exact(70));
    report.count(&Outcome::Trashed, Size::Estimated(7));
    let expected = Report {
        removed: 1,
        trashed: 2,
        freed: Size::Exact(5),
        in_trash: Size::Estimated(77),
        ..Report::default()
    };
    assert_eq!(report, expected);
}

#[test]
fn only_the_report_keeps_what_waits_in_the_trash() {
    let workshop = Workshop::with_projects(&["app"]);
    let dirs = &workshop.home.dirs;
    let run_lock = lock(dirs).unwrap();
    let mut journal = Journal::open(dirs, &run_lock).unwrap();
    let (sender, events) = mpsc::channel();
    let cancel = &workshop.cancel;
    let recorder = Recorder::new(&workshop.plan, &mut journal, false, cancel, sender);
    recorder.process(&workshop.plan.items[0], || {
        Ok(Gone::ToTheTrash {
            size: Size::Exact(70),
            has_changed_on_the_way: false,
        })
    });
    let report = recorder.conclude(None, None);
    assert_eq!((report.trashed, report.in_trash), (1, Size::Exact(70)));
    assert_eq!(report.freed, Size::Exact(0));
    let freed = events.iter().find_map(|event| match event {
        ApplyEvent::Finished { freed, .. } => Some(freed),
        ApplyEvent::GateOpened | ApplyEvent::Started(_) => None,
    });
    assert_eq!(freed, Some(Size::Exact(0)));
    let history = history(dirs).unwrap();
    assert_eq!(history.runs[0].items[0].freed, Size::Exact(0));
}
