use std::collections::BTreeSet;
use std::iter;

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
                let samples = names.into_iter().flat_map(|name| {
                    let rows = rows.iter();
                    let rows = rows.filter_map(|row| take_names_of_a_row(&parts, row, name));
                    rows.chain([fill(&parts, name)]).collect::<Vec<_>>()
                });
                for sample in samples.collect::<BTreeSet<_>>() {
                    if let Some(reason) = explain(&sample, rule.choose_method(system)) {
                        found.push(format!("{system:?} {}: {sample}: {reason}", rule.id));
                    }
                }
            }
        }
    }
    found
}

fn take_names_of_a_row(parts: &[Part], row: &str, name_below: &str) -> Option<String> {
    let names = row.split('/').map(Some).chain(iter::repeat(None));
    let names = parts.iter().zip(names).map(|pair| match pair {
        (Part::Name(part), Some(name)) => part.eq_ignore_ascii_case(name).then_some(name),
        (Part::Name(part), None) => Some(part.as_str()),
        (Part::Any, name) => Some(name.unwrap_or(name_below)),
    });
    let names: Option<Vec<&str>> = names.collect();
    Some(names?.join("/"))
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
        "paths.macos = ['~/Library/Application Support/Google/*/Default/Bookmarks']",
        "paths.macos = ['~/Library/Application Support/Google/*/*/Bookmarks']",
        "paths.windows = ['%LOCALAPPDATA%/Google/*/User Data/Default/Bookmarks']",
    ] {
        assert!(!find_protected_places(read_wrong_rule(rule)).is_empty());
    }
}
