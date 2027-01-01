use std::time::{Duration, Instant};

use super::fake_home::find_places_that_differ;
use super::overlap::find_overlaps;
use super::protected::find_protected_places;
use super::running::find_rules_that_ignore_their_program;
use super::siblings::find_what_goes_wrong_in_a_removal;
use super::{load_book, write_for_every_system};
use crate::providers::caches::tests::fixtures::{Workshop, read_book, write_rule};
use crate::safety::System;

const RULE_COUNT: usize = 500;
const LONGEST_CHECK: Duration = Duration::from_secs(20);
const SCANS: u32 = 20;
const LONGEST_EMPTY_SCAN: Duration = Duration::from_millis(50);

fn write_made_up_rule(number: usize) -> String {
    let folder = format!("~/.made-up-{number}");
    let (path, end) = match number % 5 {
        0 => (format!("~/.cache/made-up-{number}"), ""),
        1 => (format!("{folder}/*/Cache', '{folder}/*/Code Cache"), ""),
        2 => (format!("{folder}/*"), "keep = ['settings', 'token.json']"),
        3 => (format!("{folder}/versions/*"), "versions = {}"),
        _ => (format!("{folder}/one', '{folder}/two"), "min_age_days = 7"),
    };
    let lines = write_for_every_system(&path);
    let program = format!("skip_if_running = ['program-{number}']");
    write_rule(
        &format!("made-up-{number}"),
        &format!("{lines}\n{program}\n{end}"),
    )
}

#[test]
fn five_hundred_rules_are_checked_in_twenty_seconds() {
    let rules: Vec<String> = (0..RULE_COUNT).map(write_made_up_rule).collect();
    let book = read_book(&rules);
    let start = Instant::now();
    for (name, found) in [
        ("protected", find_protected_places(book)),
        ("fake home", find_places_that_differ(book)),
        ("running", find_rules_that_ignore_their_program(book)),
        ("siblings", find_what_goes_wrong_in_a_removal(book)),
        ("overlap", find_overlaps(book)),
    ] {
        assert_eq!(found, Vec::<String>::new(), "{name}");
    }
    let elapsed = start.elapsed();
    println!("{RULE_COUNT} rules checked in {elapsed:?}");
    assert!(elapsed < LONGEST_CHECK, "{elapsed:?}");
}

#[test]
fn the_book_is_looked_up_at_once_in_an_empty_home() {
    let workshop = Workshop::with_book(load_book(), System::CURRENT);
    let start = Instant::now();
    for _ in 0..SCANS {
        assert!(workshop.scan().items.is_empty());
    }
    let elapsed = start.elapsed() / SCANS;
    println!("an empty home is scanned in {elapsed:?}");
    assert!(elapsed < LONGEST_EMPTY_SCAN, "{elapsed:?}");
}
