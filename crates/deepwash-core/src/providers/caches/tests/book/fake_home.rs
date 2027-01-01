use super::planting::{find_differences, plant_book};
use super::{load_book, read_wrong_rule, write_for_every_system};
use crate::providers::caches::tests::fixtures::Workshop;
use crate::rules::RuleBook;
use crate::safety::System;

pub fn find_places_that_differ(book: &'static RuleBook) -> Vec<String> {
    let workshop = Workshop::with_book(book, System::CURRENT);
    let planted = plant_book(&workshop.home, book);
    let plan = workshop.scan();
    let mut found = find_differences(&workshop.home, book, &planted, &plan);
    found.extend(plan.notes);
    found
}

#[test]
fn each_rule_finds_its_places_and_nothing_beside_them() {
    assert_eq!(find_places_that_differ(load_book()), Vec::<String>::new());
}

#[test]
fn a_match_inside_another_match_of_its_rule_is_expected() {
    for path in ["~/.a/*/*', '~/.a/b", "~/.a/*/*/Cache', '~/.a/b/c", "~/.a/*"] {
        let book = read_wrong_rule(&write_for_every_system(path));
        assert_eq!(find_places_that_differ(book), Vec::<String>::new());
    }
}

#[test]
fn a_rule_that_finds_nothing_is_found() {
    let wrong = read_wrong_rule(&write_for_every_system("~/.cache/deepwash"));
    assert!(!find_places_that_differ(wrong).is_empty());
    let kept = write_for_every_system("~/.tool/*") + "\nkeep = ['made-up']";
    assert!(!find_places_that_differ(read_wrong_rule(&kept)).is_empty());
}
