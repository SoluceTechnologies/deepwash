use super::fixtures::Workshop;
use crate::exec::Report;
use crate::journal::Outcome;
use crate::model::{Method, Size, Target};
use crate::platform::metadata;

fn plan_with(chosen: Method) -> Workshop {
    let mut workshop = Workshop::with_projects(&["app"]);
    if let Target::Path { method, .. } = &mut workshop.plan.items[0].target {
        *method = chosen;
    }
    workshop
}

#[test]
fn a_trash_target_is_refused_until_the_trash_exists() {
    let workshop = plan_with(Method::Trash);
    let applied = workshop.apply_everything();
    let reason = applied.explain_skip("app");
    assert!(reason.contains("Trash"), "{reason}");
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
