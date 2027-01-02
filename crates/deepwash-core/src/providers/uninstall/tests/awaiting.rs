use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::fixtures::{list_all, make_snap, make_store_application};
use crate::applications::Times;
use crate::model::{ScanEvent, State};
use crate::providers::uninstall::awaiting::{
    say_what_is_awaited, tell_what_is_awaited, tell_what_is_seen,
};

#[test]
fn each_source_shows_its_applications_as_soon_as_it_answers() {
    let (sender, events) = mpsc::channel();
    let times = tell_what_is_seen(sender, false);
    times.measure_source("snap", || {
        list_all(&[make_snap("draw"), make_snap("notes")])
    });
    let seen: Vec<ScanEvent> = events.try_iter().collect();
    assert_eq!(seen.len(), 2);
    for event in seen {
        let ScanEvent::Seen(item) = event else {
            panic!("{event:?}");
        };
        assert!(matches!(item.state, State::Skipped(_)) && !item.preselected);
    }
}

#[test]
fn root_sees_nothing_of_a_person_arrive() {
    let (sender, events) = mpsc::channel();
    let times = tell_what_is_seen(sender, true);
    times.measure_source("store", || list_all(&[make_store_application("a_b")]));
    assert_eq!(events.try_iter().count(), 0);
}

#[test]
fn a_slow_source_is_named_while_it_is_awaited() {
    let (sender, events) = mpsc::channel();
    let times = Times::default();
    tell_what_is_awaited(&times, &sender, || {
        times.measure("question 'made-up'", || {
            times.measure("debian", || thread::sleep(Duration::from_millis(2_300)));
        });
    });
    let awaited: Vec<ScanEvent> = events.try_iter().collect();
    let expected = say_what_is_awaited(&["the packages of apt"]);
    assert!(expected.starts_with("Waiting for the packages of apt."));
    assert_eq!(awaited, [ScanEvent::Waits(expected)]);
    assert!(times.list_sources_at_work().is_empty());
}
