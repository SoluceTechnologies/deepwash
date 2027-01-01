use super::places::{Part, choose_names_for_the_wildcards, fill, list_places, split_below_home};
use super::{SYSTEMS, load_book, read_wrong_rule, write_for_every_system};
use crate::rules::RuleBook;
use crate::safety::tests::open_caches::{list_protected_rows, protect_made_up_home};

pub fn find_protected_places(book: &RuleBook) -> Vec<String> {
    let mut found = Vec::new();
    for system in SYSTEMS {
        let explain = protect_made_up_home(system);
        let rows = list_protected_rows(system);
        for rule in book.iterate_for(system) {
            for place in list_places(rule, system) {
                let parts = split_below_home(&place.pattern);
                let names = choose_names_for_the_wildcards(&parts, system);
                let samples = names.into_iter().map(|name| fill(&parts, name));
                let rows = rows
                    .iter()
                    .filter_map(|row| take_names_of_a_row(&parts, row));
                for sample in samples.chain(rows) {
                    if let Some(reason) = explain(&sample) {
                        found.push(format!("{system:?} {}: {sample}: {reason}", rule.id));
                    }
                }
            }
        }
    }
    found
}

fn take_names_of_a_row(parts: &[Part], row: &str) -> Option<String> {
    let names: Vec<&str> = row.split('/').collect();
    let names = names.get(..parts.len())?;
    let can_be_reached = parts.iter().zip(names).all(|(part, name)| match part {
        Part::Name(part) => part.eq_ignore_ascii_case(name),
        Part::Any => true,
    });
    can_be_reached.then(|| names.join("/"))
}

#[test]
fn no_place_of_the_book_is_protected_or_holds_what_is() {
    assert_eq!(find_protected_places(load_book()), Vec::<String>::new());
}

#[test]
fn a_rule_that_reaches_a_protected_place_is_found() {
    for path in ["~/.ssh/keys", "~/.docker/*", "~/.config/deepwash/x"] {
        let wrong = read_wrong_rule(&write_for_every_system(path));
        let found = find_protected_places(wrong);
        assert!(!found.is_empty(), "{path}");
        assert!(found[0].contains("wrong: "), "{found:?}");
    }
    for rule in [
        "paths.windows = ['%LOCALAPPDATA%/Google/*']",
        "paths.windows = ['%LOCALAPPDATA%/Google/Chrome/User Data/*']",
        "paths.macos = ['~/Library/Application Support/Google/*']",
        "paths.linux = ['~/.config/google-chrome/*/Service Worker']",
        "paths.linux = ['~/.config/BraveSoftware/*/Default/Cache']",
    ] {
        assert!(!find_protected_places(read_wrong_rule(rule)).is_empty());
    }
}
