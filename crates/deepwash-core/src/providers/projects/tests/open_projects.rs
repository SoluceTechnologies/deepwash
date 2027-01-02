use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

use crate::model::{CancelToken, ScanEvent, Size};
use crate::providers::projects::open_project::OpenProject;
use crate::providers::projects::pending_item::PendingItem;

fn make_item(cancel: &CancelToken) -> (PendingItem, Receiver<ScanEvent>) {
    let (events, received) = channel();
    let item = PendingItem {
        id: "target".into(),
        shown_project: Path::new("app").into(),
        size: Size::Exact(1),
        last_used: None,
        has_known_doubts: false,
        doubts: Vec::new(),
        recent_days: 7,
        events,
        cancel: cancel.clone(),
    };
    (item, received)
}

fn read_tick(received: &Receiver<ScanEvent>) -> bool {
    match received.try_recv() {
        Ok(ScanEvent::Sized { preselected, .. }) => preselected,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_item_is_announced_when_its_project_was_read_and_at_once_after_that() {
    let project = OpenProject::start(Path::new("app"));
    let end = project.watch_end();
    let (first, received_first) = make_item(&CancelToken::new());
    end.announce(first);
    assert!(received_first.try_recv().is_err(), "announced too early");
    project.note_unread_part();
    drop(project);
    assert!(!read_tick(&received_first));
    let (second, received_second) = make_item(&CancelToken::new());
    end.announce(second);
    assert!(!read_tick(&received_second));
}

#[test]
fn nothing_is_announced_when_the_scan_was_cancelled_meanwhile() {
    let project = OpenProject::start(Path::new("app"));
    let cancel = CancelToken::new();
    let (item, received) = make_item(&cancel);
    project.watch_end().announce(item);
    cancel.cancel();
    drop(project);
    assert!(received.try_recv().is_err());
}
