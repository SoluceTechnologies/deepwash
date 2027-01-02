use std::time::Duration;

use deepwash_core::metrics::{Battery, Snapshot};
use deepwash_core::model::{Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{GB, MB};
use super::objects::list_objects;
use super::person::Person;
use super::plans::finish;
use super::recorded::compare;
use super::samples::{
    describe_first_second, describe_full_computer, describe_laptop, judge, see_state,
};
use super::watching_sensors::{see_sensors, sensor};
use crate::tui::message::{Message, Screen};

fn see(change: impl FnOnce(&mut Snapshot)) -> String {
    let mut snapshot = describe_laptop();
    change(&mut snapshot);
    see_state(snapshot).look()
}

#[test]
fn the_page_says_how_old_its_values_are() {
    let mut person = see_state(describe_laptop());
    person.wait(Duration::from_secs(2));
    assert!(person.look().contains("started 4 days 1 h ago"));
    person.wait(Duration::from_secs(38));
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        let screen = person.look();
        assert!(screen.contains("read 40 s ago"), "{screen}");
        assert!(!screen.contains("started"), "{screen}");
    }
    person.wait(Duration::from_secs(80));
    assert!(
        person.look().contains("read 2 min ago"),
        "{}",
        person.look()
    );
    let sample = judge(describe_full_computer());
    person.app.update(Message::Sampled(sample));
    assert!(!person.look().contains("read "), "{}", person.look());
    person.wait(Duration::from_secs(5));
    let screen = person.look();
    assert!(screen.contains("read 5 s ago"), "{screen}");
    assert!(screen.contains("25 of 100  the disk"), "{screen}");
}

#[test]
fn the_age_is_drawn_again_each_second_without_any_news() {
    let mut person = see_state(describe_laptop());
    person.wait(Duration::from_secs(10));
    person.show();
    let mut drawings = 0;
    for _ in 0..8 {
        person.now += Duration::from_millis(400);
        person.app.update(Message::Tick(person.now));
        drawings += usize::from(person.app.take_need_for_drawing());
    }
    assert_eq!(drawings, 3);
    let mut elsewhere = see_state(describe_laptop());
    elsewhere.open_page(Screen::Overview);
    elsewhere.finish_scan(Tool::Docker, list_objects());
    elsewhere.finish_scan(Tool::Purge, Vec::new());
    elsewhere.finish_scan(Tool::Clean, Vec::new());
    elsewhere.wait(Duration::from_secs(10));
    elsewhere.now += Duration::from_millis(400);
    elsewhere.app.update(Message::Tick(elsewhere.now));
    assert!(!elsewhere.app.take_need_for_drawing());
}

#[test]
fn a_label_never_runs_into_its_value() {
    let mut person = see_state(describe_first_second());
    for (width, height) in [(90, 30), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        for _ in 0..12 {
            let screen = person.look();
            for line in screen.lines().filter(|line| line.contains("with the next")) {
                let (before, _) = line.split_once("with the next").unwrap();
                assert!(before.ends_with(' '), "{width}: {line}");
            }
            assert!(!screen.contains('…'), "{width}\n{screen}");
            person.press_now(KeyCode::Down);
        }
    }
    let mut snapshot = describe_full_computer();
    for disk in &mut snapshot.disks {
        disk.place = format!("/srv/{}", "long-name-of-an-office".repeat(4)).into();
    }
    let mut person = see_state(snapshot);
    for (width, height) in [(90, 40), (70, 40), (60, 40)] {
        person.resize(width, height);
        let screen = person.look();
        let (before, _) = screen.split_once("on a server, not asked").unwrap();
        assert!(before.ends_with(' '), "{screen}");
    }
}

#[test]
fn the_page_in_the_narrowest_window_with_two_columns() {
    let mut person = see_state(describe_first_second());
    compare(&mut person, "status_first", (90, 30));
    let mut person = see_state(describe_laptop());
    compare(&mut person, "status", (90, 30));
}

#[test]
fn no_unit_is_cut_at_90_columns() {
    let mut snapshot = describe_laptop();
    for disk in &mut snapshot.disks {
        disk.read.as_mut().unwrap().bytes_per_second = 999 * MB;
        disk.written.as_mut().unwrap().bytes_per_second = 999 * MB;
    }
    let mut person = see_state(snapshot);
    person.resize(90, 40);
    let screen = person.look();
    assert_eq!(screen.matches("read 999 MB/s").count(), 2, "{screen}");
    assert_eq!(screen.matches("written 999 MB/s").count(), 2, "{screen}");
}

#[test]
fn the_page_never_contradicts_the_score() {
    let battery = |left: f64| {
        see(|snapshot| {
            let capacity_left = deepwash_core::metrics::Percent::new(left);
            let battery = snapshot.battery.take().unwrap();
            snapshot.battery = Some(Battery {
                capacity_left,
                ..battery
            });
        })
    };
    for (left, written) in [(79.6, "79 %"), (59.7, "59 %")] {
        let screen = battery(left);
        assert!(
            screen.contains(&format!("holds {written} of its")),
            "{screen}"
        );
        assert!(screen.contains(&format!("holds {written} of")), "{screen}");
        assert!(screen.contains("! costs"), "{screen}");
    }
    let screen = see_sensors(vec![sensor("chip", 85.4, Some(85.0))]).look();
    for expected in ["85.4 degrees", "its limit is 85.0 degrees", "! costs 25"] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
    let screen = see(|snapshot| snapshot.memory.available = Some(32 * GB / 1_000 * 149));
    assert!(screen.contains("14 % of the memory"), "{screen}");
    assert!(screen.contains(" 86 %"), "{screen}");
    let screen = see(|snapshot| {
        snapshot.memory.available = Some(4 * GB);
        snapshot.memory.swap_used = Some(8 * GB / 1_000 * 517);
    });
    assert!(screen.contains(" 51 %"), "{screen}");
    let screen = see(|snapshot| snapshot.disks[0].free = Some(500 * GB / 1_000 * 99));
    assert!(screen.contains("'/' has 9 % free"), "{screen}");
    assert!(screen.contains(" 91 %"), "{screen}");
}

#[test]
fn a_disk_is_full_only_when_nothing_is_free() {
    let screen = see(|snapshot| snapshot.disks[0].free = Some(700 * MB));
    assert!(screen.contains(" 99 %"), "{screen}");
    assert!(!screen.contains("100 %"), "{screen}");
    let screen = see(|snapshot| snapshot.disks[0].free = Some(0));
    assert!(screen.contains("100 %"), "{screen}");
}

#[test]
fn the_title_speaks_of_sensors_and_folders_as_the_rows_do() {
    let screen = see_sensors(vec![sensor("spd5118 temp1", 90.0, Some(85.0))]).look();
    let title = screen.lines().next().unwrap();
    assert!(
        title.contains("the sensor 'memory module' is at 90"),
        "{title}"
    );
    let screen = see_state(describe_full_computer()).look();
    let title = screen.lines().next().unwrap();
    assert!(
        title.contains("the disk '~/Videos' has only 700 MB"),
        "{title}"
    );
}

#[test]
fn what_the_engines_hold_is_at_least_when_something_is_missing() {
    let mut scanned = finish(list_objects(), Vec::new());
    scanned.findings.plan.is_incomplete = true;
    for item in &mut scanned.findings.plan.items {
        item.size = Size::Exact(GB);
    }
    let mut person = Person::open(Screen::Overview);
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Ok(scanned)));
    person.open_page(Screen::Status);
    let sample = judge(describe_laptop());
    person.app.update(Message::Sampled(sample));
    assert!(person.look().contains("≥ 6 GB"), "{}", person.look());
}
