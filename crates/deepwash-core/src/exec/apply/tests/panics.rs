use super::fake_engine::{FakeEngine, PANICKING, describe_object};
use super::fixtures::Workshop;
use crate::journal::{Outcome, history};
use crate::model::{DockerKind, Item};
use crate::safety::Guard;

struct PanickingGuard;

impl Guard for PanickingGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        assert!(item.id != "bad", "a defect\u{1b} of the guard");
        Ok(())
    }
}

#[test]
fn a_panic_in_one_folder_loses_neither_the_others_nor_the_report() {
    let mut workshop = Workshop::with_projects(&["first", "bad", "last"]);
    workshop.guard_with(PanickingGuard);

    let applied = workshop.apply_everything();

    let reason = applied.explain_failure("bad");
    assert!(reason.contains("a defect\u{fffd} of the guard"), "{reason}");
    assert!(reason.contains("part of it may be gone"), "{reason}");
    assert_eq!((applied.report.removed, applied.report.failed), (2, 1));
    let runs = history(&workshop.home.dirs).unwrap().runs;
    assert!(runs[0].items.iter().all(|item| item.outcome.is_some()));
}

#[test]
fn a_panic_in_one_engine_object_does_not_stop_the_others() {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_object(DockerKind::Network, PANICKING, &[]));
    workshop.add_item(describe_object(DockerKind::Network, "other", &[]));
    let applied = workshop.apply_with_engine(&FakeEngine::default());
    assert!(
        applied
            .explain_failure(PANICKING)
            .contains("a defect of the engine")
    );
    assert_eq!(*applied.outcome("other"), Outcome::Removed);
}
