use super::fake_home::find_places_that_differ;
use super::places::{Part, list_places, split_below_home};
use super::{SYSTEMS, load_book, read_wrong_rule, write_for_every_system};
use crate::providers::caches::tests::fixtures::{read_book, write_rule};
use crate::providers::projects::RULES;
use crate::rules::{Rule, RuleBook, may_hold_data};
use crate::safety::System;

struct Reach<'a> {
    rule: &'a Rule,
    parts: Vec<Part>,
}

impl Reach<'_> {
    fn matches(&self, name: &str) -> bool {
        !self.rule.keeps(name) && !may_hold_data(name)
    }

    fn meets(&self, other: &Self, system: System) -> bool {
        let mut pairs = self.parts.iter().zip(&other.parts);
        pairs.all(|pair| match pair {
            (Part::Name(name), Part::Name(other)) => {
                name == other || system != System::Linux && name.eq_ignore_ascii_case(other)
            }
            (Part::Any, Part::Name(name)) => self.matches(name),
            (Part::Name(name), Part::Any) => other.matches(name),
            (Part::Any, Part::Any) => true,
        })
    }

    fn write(&self) -> String {
        format!("{} {}", self.rule.id, super::places::fill(&self.parts, "*"))
    }
}

pub fn find_overlaps(book: &RuleBook) -> Vec<String> {
    let mut found = Vec::new();
    for system in SYSTEMS {
        let rules = book.iterate_for(system);
        let reaches: Vec<Reach> = rules
            .flat_map(|rule| {
                list_places(rule, system).map(move |place| Reach {
                    rule,
                    parts: split_below_home(&place.pattern),
                })
            })
            .collect();
        for (index, reach) in reaches.iter().enumerate() {
            let earlier = reaches[..index].iter();
            let others = earlier.filter(|other| other.rule.id != reach.rule.id);
            let met = others.filter(|other| reach.meets(other, system));
            found.extend(
                met.map(|other| format!("{system:?} {} meets {}", reach.write(), other.write())),
            );
            if is_offered_as_build_output(&reach.parts) {
                found.push(format!("{system:?} {} is build output", reach.write()));
            }
        }
    }
    found
}

fn is_offered_as_build_output(parts: &[Part]) -> bool {
    let Some(Part::Name(last)) = parts.last() else {
        return false;
    };
    let mut names = RULES.iter().flat_map(|rule| rule.folders);
    names.any(|name| name.eq_ignore_ascii_case(last))
}

#[test]
fn no_folder_belongs_to_two_rules_or_to_a_project() {
    assert_eq!(find_overlaps(load_book()), Vec::<String>::new());
}

#[test]
fn two_rules_that_meet_are_found() {
    let first = "~/.tool/cache";
    for (second, meets) in [
        ("~/.tool/*", true),
        ("~/.tool/cache/pages", true),
        ("~/.tool/*/pages", true),
        ("~/.tool/pages", false),
        ("~/.tools/*", false),
    ] {
        let rules = [first, second].map(write_for_every_system);
        for rules in [[&rules[0], &rules[1]], [&rules[1], &rules[0]]] {
            let book = read_book(&[write_rule("one", rules[0]), write_rule("two", rules[1])]);
            assert_eq!(!find_overlaps(book).is_empty(), meets, "{second}");
        }
    }
    let keeping = write_for_every_system("~/.tool/*") + "\nkeep = ['cache']";
    let rules = [
        write_rule("one", &write_for_every_system(first)),
        write_rule("two", &keeping),
    ];
    let book = read_book(&rules);
    assert_eq!(find_overlaps(book), Vec::<String>::new());
    assert_eq!(find_places_that_differ(book), Vec::<String>::new());
}

#[test]
fn a_folder_that_a_project_offers_is_found() {
    for path in [
        "~/.tool/node_modules",
        "~/go/pkg/vendor",
        "~/.tool/*/Target",
    ] {
        let wrong = read_wrong_rule(&write_for_every_system(path));
        assert!(!find_overlaps(wrong).is_empty(), "{path}");
    }
}
