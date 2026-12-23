use std::path::PathBuf;

use super::fixtures::Workshop;
use crate::exec::apply::path_items::ITEMS_AT_ONCE;
use crate::journal::Outcome;
use crate::model::{CancelToken, Item};
use crate::safety::Guard;

const ITEMS: usize = 40;

struct CancellingGuard(CancelToken);

impl Guard for CancellingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        self.0.cancel();
        Ok(())
    }
}

fn add_many_projects(workshop: &mut Workshop) -> Vec<(String, PathBuf)> {
    (0..ITEMS)
        .map(|index| {
            let name = format!("app-{index}");
            let target = workshop.add_project(&name);
            (name, target)
        })
        .collect()
}

#[test]
fn cancel_finishes_current_item_only() {
    let mut workshop = Workshop::new();
    let projects = add_many_projects(&mut workshop);
    workshop.guard_with(CancellingGuard(workshop.cancel.clone()));

    let applied = workshop.apply_everything();

    let started = applied.list_started();
    assert!((1..=ITEMS_AT_ONCE).contains(&started.len()));
    for (name, target) in projects {
        if started.contains(&name.as_str()) {
            assert_eq!(*applied.outcome(&name), Outcome::Removed);
            assert!(!target.exists());
        } else {
            assert!(applied.explain_skip(&name).contains("cancelled"));
            assert!(target.join("debug/app").exists());
        }
    }
    assert!(applied.report.cancelled);
    assert_eq!(applied.report.removed as usize, started.len());
    assert_eq!(applied.report.skipped as usize, ITEMS - started.len());
}

#[test]
fn cancelling_before_the_start_removes_nothing() {
    let workshop = Workshop::with_projects(&["app"]);
    workshop.cancel.cancel();
    let applied = workshop.apply_everything();
    assert!(applied.report.cancelled);
    assert!(applied.list_started().is_empty());
    assert!(workshop.target("app").exists());
}

#[test]
fn a_run_that_did_everything_is_not_reported_as_cancelled() {
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.guard_with(CancellingGuard(workshop.cancel.clone()));
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.removed, 1);
    assert!(!applied.report.cancelled);
}
