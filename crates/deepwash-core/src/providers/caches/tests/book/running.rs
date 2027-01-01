use std::slice;

use super::planting::plant_book;
use super::{load_book, read_wrong_rule, write_for_every_system};
use crate::model::CancelToken;
use crate::platform::MadeUpProgram;
use crate::providers::caches::objection::Objection;
use crate::providers::caches::offer::Reached;
use crate::providers::caches::survey::Survey;
use crate::providers::caches::tests::fixtures::Workshop;
use crate::rules::RuleBook;
use crate::safety::System;

const RULES_WITHOUT_A_PROGRAM: [(&str, &str); 1] = [(
    "playwright-browsers",
    "any program of a project may start these browsers, and they run from the cache itself, so a \
     running one is found there",
)];

pub fn find_rules_that_ignore_their_program(book: &'static RuleBook) -> Vec<String> {
    let mut workshop = Workshop::with_book(book, System::CURRENT);
    plant_book(&workshop.home, book);
    let mut found = Vec::new();
    for rule in book.iterate_for(System::CURRENT) {
        let Some(program) = rule.skip_if_running.first() else {
            continue;
        };
        workshop.programs = vec![MadeUpProgram::named(program)];
        let (count, offered) = workshop.with_surroundings(|surroundings| {
            let cancel = CancelToken::new();
            let survey = Survey::new(&workshop.dirs(), surroundings, &cancel);
            let offers = survey.search(rule).reached;
            let is_offered = |place: &&Reached| {
                let is_running = matches!(place.objection, Some(Objection::Running(_)));
                place.stays.is_none() && !is_running
            };
            let offered = offers.iter().filter(is_offered);
            (offers.len(), offered.count())
        });
        if count == 0 || offered > 0 {
            found.push(format!("{}: {offered} of {count} are offered", rule.id));
        }
    }
    found
}

pub fn list_rules_without_a_program(book: &RuleBook) -> Vec<&str> {
    let rules = book.iterate();
    let rules = rules.filter(|rule| rule.skip_if_running.is_empty());
    rules.map(|rule| rule.id.as_str()).collect()
}

#[test]
fn every_place_of_a_rule_is_skipped_while_its_program_runs() {
    let found = find_rules_that_ignore_their_program(load_book());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_rule_without_a_program_says_why_here() {
    let explained = RULES_WITHOUT_A_PROGRAM.map(|(id, _)| id);
    assert_eq!(list_rules_without_a_program(load_book()), explained);
    let wrong = read_wrong_rule(&write_for_every_system("~/.cache/tool"));
    assert_eq!(
        list_rules_without_a_program(wrong),
        slice::from_ref(&"wrong")
    );
}
