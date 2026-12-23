use super::fixtures::Workshop;
use crate::exec::ApplyEvent;
use crate::exec::apply::order::split_into_waves;
use crate::journal::Outcome;
use crate::model::{CancelToken, Item};
use crate::safety::Guard;

const TOP: &str = "mono";
const PACKAGES: usize = 20;

struct GuardThatChangesTheRun {
    cancel: CancelToken,
    panics_on: Option<String>,
}

impl Guard for GuardThatChangesTheRun {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        assert!(self.panics_on.as_ref() != Some(&item.id), "broken guard");
        if self.panics_on.is_none() {
            self.cancel.cancel();
        }
        Ok(())
    }
}

fn name_package(index: usize) -> String {
    format!("{TOP}/packages/package-{index}")
}

fn write_workspace() -> Workshop {
    let mut workshop = Workshop::with_projects(&[TOP]);
    for index in 0..PACKAGES {
        workshop.add_project(&name_package(index));
    }
    workshop
}

fn list_waves(workshop: &Workshop) -> Vec<Vec<String>> {
    let items: Vec<&Item> = workshop.plan.items.iter().collect();
    let list_ids = |wave: &Vec<&Item>| wave.iter().map(|item| item.id.clone()).collect();
    split_into_waves(&items).iter().map(list_ids).collect()
}

#[test]
fn a_folder_starts_after_the_end_of_every_item_below_its_parent() {
    let applied = write_workspace().apply_everything();
    assert_eq!(applied.report.removed as usize, PACKAGES + 1);
    let is_start_of_top =
        |event: &ApplyEvent| matches!(event, ApplyEvent::Started(id) if id == TOP);
    let start = applied.events.iter().position(is_start_of_top).unwrap();
    assert_eq!(start, 2 * PACKAGES);
}

#[test]
fn projects_that_hold_nothing_of_each_other_go_together() {
    let mut workshop = Workshop::with_projects(&["first", "second", "group/third"]);
    let beside = workshop.home.create_folder("projects/first/dist");
    workshop.add_folder("beside", &beside);
    assert_eq!(
        list_waves(&workshop),
        [["first", "second", "group/third", "beside"]]
    );
}

#[test]
fn each_level_of_nested_projects_waits_for_the_deeper_one() {
    let workshop = Workshop::with_projects(&["a", "a/b", "a/b/c", "other"]);
    let expected: [&[&str]; 3] = [&["a/b/c", "other"], &["a/b"], &["a"]];
    assert_eq!(list_waves(&workshop), expected);
}

#[test]
fn a_kept_item_below_does_not_keep_the_folder_above() {
    let workshop = write_workspace();
    let kept = name_package(0);
    let secret = format!("projects/{kept}/target/.ssh/key");
    workshop.home.create_file(&secret);
    let applied = workshop.apply_everything();
    assert!(matches!(applied.outcome(&kept), Outcome::Skipped(_)));
    assert_eq!(*applied.outcome(TOP), Outcome::Removed);
}

#[test]
fn a_panic_below_does_not_keep_the_folder_above() {
    let mut workshop = write_workspace();
    workshop.guard_with(GuardThatChangesTheRun {
        cancel: workshop.cancel.clone(),
        panics_on: Some(name_package(0)),
    });
    let applied = workshop.apply_everything();
    assert!(!applied.explain_failure(&name_package(0)).is_empty());
    assert_eq!(*applied.outcome(TOP), Outcome::Removed);
}

#[test]
fn a_cancelled_run_leaves_the_folder_above() {
    let mut workshop = write_workspace();
    workshop.guard_with(GuardThatChangesTheRun {
        cancel: workshop.cancel.clone(),
        panics_on: None,
    });
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip(TOP).contains("cancelled"));
    assert!(workshop.target(TOP).exists());
}

#[test]
fn an_item_blocked_by_the_folder_above_goes_after_it() {
    let mut workshop = write_workspace();
    workshop.plan.items[1].blocked_by = vec![TOP.into()];
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.removed as usize, PACKAGES + 1);
    assert_eq!(
        applied.list_started().last(),
        Some(&name_package(0).as_str())
    );
}

#[test]
fn folders_above_a_blocked_item_still_go_from_the_deepest() {
    let mut workshop = Workshop::with_projects(&["a", "a/b", "a/b/c"]);
    workshop.plan.items[2].blocked_by = vec!["a".into()];
    assert_eq!(list_waves(&workshop), [["a/b"], ["a"], ["a/b/c"]]);
}
