use std::time::Duration;

use crate::exec::owner::registered::waiting::{Ending, Family, Look, Waiting};
use crate::platform::RunningProgram;

const LIMIT: Duration = Duration::from_secs(60);

fn wait(looks: &[(u64, Option<bool>, bool, bool)]) -> Option<(u64, Ending)> {
    let mut waiting = Waiting::new(LIMIT);
    looks
        .iter()
        .find_map(|(second, is_registered, is_open, must_stop)| {
            let look = Look {
                is_registered: *is_registered,
                is_open: *is_open,
                must_stop: *must_stop,
            };
            let ending = waiting.find_ending(Duration::from_secs(*second), look)?;
            Some((*second, ending))
        })
}

const HERE: Option<bool> = Some(true);
const GONE: Option<bool> = Some(false);

#[test]
fn an_application_is_gone_when_its_key_is() {
    let looks = [
        (0, HERE, true, false),
        (1, GONE, true, false),
        (2, GONE, false, false),
    ];
    assert_eq!(wait(&looks), Some((2, Ending::Gone)));
}

#[test]
fn an_uninstaller_that_was_cancelled_is_not_removed_and_not_failed() {
    let looks = [
        (0, HERE, true, false),
        (30, HERE, false, false),
        (32, HERE, false, false),
        (33, HERE, false, false),
    ];
    assert_eq!(wait(&looks), Some((33, Ending::StillInstalled)));
}

#[test]
fn a_program_that_appears_a_moment_later_is_waited_for() {
    let looks = [
        (0, HERE, false, false),
        (2, HERE, true, false),
        (4, HERE, false, false),
        (6, HERE, false, false),
        (7, GONE, false, false),
    ];
    assert_eq!(wait(&looks), Some((7, Ending::Gone)));
}

#[test]
fn a_page_that_stays_open_at_the_end_does_not_hold_the_run() {
    let looks = [
        (5, GONE, true, false),
        (14, GONE, true, false),
        (15, GONE, true, false),
    ];
    assert_eq!(wait(&looks), Some((15, Ending::Gone)));
}

#[test]
fn the_person_or_the_time_ends_the_wait_and_nothing_is_known() {
    let stopped = [(1, HERE, true, false), (2, HERE, true, true)];
    assert_eq!(wait(&stopped), Some((2, Ending::StillOpen)));
    let long = [(59, HERE, true, false), (60, HERE, true, false)];
    assert_eq!(wait(&long), Some((60, Ending::TooLong)));
    let silent = [(1, None, false, false), (4, None, false, false)];
    assert_eq!(wait(&silent), Some((4, Ending::NotKnown)));
}

#[test]
fn a_person_who_stops_waiting_leaves_an_uninstaller_open_even_when_the_key_is_gone() {
    assert_eq!(wait(&[(5, GONE, true, true)]), Some((5, Ending::StillOpen)));
    assert_eq!(wait(&[(5, GONE, false, true)]), Some((5, Ending::Gone)));
}

fn list(programs: &[(u32, u32, u64)]) -> Vec<RunningProgram> {
    let programs = programs.iter();
    programs
        .map(|(id, parent, started)| RunningProgram {
            id: *id,
            parent: (*parent > 0).then_some(*parent),
            started: *started,
        })
        .collect()
}

#[test]
fn what_the_uninstaller_starts_is_followed_after_its_own_end() {
    let mut family = Family::new(10, 100);
    assert!(!family.has_a_running_child(&list(&[(1, 0, 5), (10, 1, 100)])));
    assert!(family.has_a_running_child(&list(&[(12, 11, 101), (11, 10, 100)])));
    assert!(family.has_a_running_child(&list(&[(13, 12, 102), (1, 0, 5)])));
    assert!(!family.has_a_running_child(&list(&[(1, 0, 5), (20, 1, 103)])));
}

#[test]
fn a_program_that_does_not_tell_when_it_started_counts_as_a_child() {
    let mut family = Family::new(10, 100);
    assert!(family.has_a_running_child(&list(&[(12, 10, 0)])));
    assert!(family.has_a_running_child(&list(&[(12, 10, 0), (13, 12, 101)])));
    assert!(family.has_a_running_child(&list(&[(13, 12, 101)])));
    assert!(!family.has_a_running_child(&list(&[(14, 1, 0)])));
}

#[test]
fn an_older_program_is_never_taken_for_a_child() {
    let mut family = Family::new(10, 100);
    assert!(!family.has_a_running_child(&list(&[(99, 10, 99)])));
    assert!(family.has_a_running_child(&list(&[(12, 10, 101)])));
    assert!(!family.has_a_running_child(&list(&[(12, 1, 150)])));
    assert!(!family.has_a_running_child(&list(&[(30, 12, 100)])));
}
