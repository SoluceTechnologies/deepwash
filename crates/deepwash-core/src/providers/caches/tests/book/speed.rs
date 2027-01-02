use std::env;
use std::time::{Duration, Instant};

use super::fake_home::find_places_that_differ;
use super::overlap::find_overlaps;
use super::protected::find_protected_places;
use super::running::find_rules_that_ignore_their_program;
use super::siblings::find_what_goes_wrong_in_a_removal;
use super::{load_book, write_for_every_system};
use crate::providers::caches::tests::fixtures::{Workshop, read_book, write_rule};
use crate::rules::RuleBook;
use crate::safety::System;

const MEASURE: &str = "DEEPWASH_TEST_SPEED";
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

fn is_measured() -> bool {
    env::var_os(MEASURE).is_some()
}

type Check = fn(&'static RuleBook) -> Vec<String>;

const CHECKS: [(&str, Check); 5] = [
    ("protected", |book| find_protected_places(book)),
    ("fake home", find_places_that_differ),
    ("running", find_rules_that_ignore_their_program),
    ("siblings", |book| find_what_goes_wrong_in_a_removal(book)),
    ("overlap", |book| find_overlaps(book)),
];

#[test]
fn a_book_of_many_rules_passes_every_check_in_time() {
    let count = if is_measured() { 500 } else { 50 };
    let rules: Vec<String> = (0..count).map(write_made_up_rule).collect();
    let book = read_book(&rules);
    let start = Instant::now();
    for (name, check) in CHECKS {
        let started = Instant::now();
        assert_eq!(check(book), Vec::<String>::new(), "{name}");
        println!("{name}: {:?} for {count} rules", started.elapsed());
    }
    let elapsed = start.elapsed();
    assert!(!is_measured() || elapsed < LONGEST_CHECK, "{elapsed:?}");
}

#[test]
fn the_book_is_looked_up_at_once_in_an_empty_home() {
    let workshop = Workshop::with_book(load_book(), System::CURRENT);
    let scans = (0..SCANS).map(|_| {
        let start = Instant::now();
        assert!(workshop.scan().items.is_empty());
        start.elapsed()
    });
    let fastest = scans.min().unwrap();
    println!("an empty home is scanned in {fastest:?}");
    assert!(fastest < LONGEST_EMPTY_SCAN, "{fastest:?}");
}
