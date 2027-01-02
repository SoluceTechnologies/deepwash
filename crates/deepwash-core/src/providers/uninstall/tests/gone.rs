use super::fixtures::{TestHome, list_all, make_bundle, make_snap};
use crate::applications::{Identifier, Installed, SourceProblem};
use crate::providers::uninstall::{LeftoverKind, Leftovers, SearchedElsewhere};
use crate::safety::System;

const CACHE: &str = "Library/Caches/com.acme.draw";

fn find(home: &TestHome, system: System, identifier: &Identifier, all: &Installed) -> Leftovers {
    let elsewhere = SearchedElsewhere::default();
    let search = home.start_search(system, all, Some(&elsewhere)).unwrap();
    search.find_left_by_what_is_gone(identifier)
}

fn name_bundle(identifier: &str) -> Identifier {
    Identifier::BundleId(identifier.into())
}

fn make_home() -> TestHome {
    TestHome::with(&[
        "Library/Caches/com.acme.draw/file",
        "Library/Caches/com.apple.draw/file",
        "Library/Caches/com.electron.draw/file",
        "Library/Group Containers/ABC.com.acme.draw/file",
    ])
}

#[test]
fn one_search_answers_for_many_identifiers() {
    let home = make_home();
    let installed = list_all(&[make_bundle("Notes", "com.acme.notes")]);
    let elsewhere = SearchedElsewhere::default();
    let search = home
        .start_search(System::MacOs, &installed, Some(&elsewhere))
        .unwrap();
    for (identifier, expected) in [("com.acme.draw", 1), ("com.acme.notes", 0), ("org.none", 0)] {
        let leftovers = search.find_left_by_what_is_gone(&name_bundle(identifier));
        assert_eq!(leftovers.found.len(), expected, "{identifier}");
    }
}

#[test]
fn what_is_gone_needs_a_list_without_any_doubt() {
    let home = make_home();
    let draw = name_bundle("com.acme.draw");
    let installed = list_all(&[]);
    let found = find(&home, System::MacOs, &draw, &installed);
    assert_eq!(
        home.shorten_all(&found),
        [(CACHE.to_string(), LeftoverKind::Cache)]
    );
    assert_eq!(found.left_alone, []);
    let mut partly_read = list_all(&[]);
    partly_read.readable_traces.clear();
    let shorter = list_all(&[make_bundle("Acme", "com.acme")]);
    let longer = list_all(&[make_bundle("Helper", "com.acme.draw.helper")]);
    let same = list_all(&[make_bundle("Draw", "com.acme.Draw")]);
    for installed in [partly_read, shorter, longer, same] {
        let leftovers = find(&home, System::MacOs, &draw, &installed);
        assert_eq!(leftovers.found, [], "{installed:?}");
        assert_eq!(leftovers.left_alone.len(), 1);
    }
    let unreadable = SearchedElsewhere {
        unreadable: vec![SourceProblem {
            source: None,
            why: "a disk".into(),
        }],
        ..SearchedElsewhere::default()
    };
    for elsewhere in [None, Some(&unreadable)] {
        let search = home.start_search(System::MacOs, &installed, elsewhere);
        let leftovers = search.unwrap().find_left_by_what_is_gone(&draw);
        assert_eq!(leftovers.found, []);
    }
}

#[test]
fn a_part_of_the_system_and_a_default_identifier_are_never_gone() {
    let home = make_home();
    for identifier in ["com.apple.draw", "com.electron.draw"] {
        let leftovers = find(
            &home,
            System::MacOs,
            &name_bundle(identifier),
            &list_all(&[]),
        );
        assert_eq!(leftovers.found, [], "{identifier}");
        assert_eq!(leftovers.left_alone.len(), 1);
    }
}

#[test]
fn an_installed_entry_that_looks_like_the_one_asked_for_still_counts() {
    let home = TestHome::with(&["snap/draw/file"]);
    let installed = list_all(&[make_snap("draw")]);
    let draw = Identifier::SnapName("draw".into());
    let leftovers = find(&home, System::Linux, &draw, &installed);
    assert_eq!(leftovers.found, []);
}

#[test]
fn only_names_in_the_strict_form_of_their_kind_are_looked_for() {
    let home = TestHome::with(&[
        "AppData/Local/Packages/Acme.Draw_0123456789abc/file",
        "AppData/Local/Packages/Acme.Draw/file",
        "AppData/Local/Packages/windows_ie_ac_001/file",
        "snap/Draw it/file",
        ".var/app/draw/file",
        "Library/Caches/Draw/file",
    ]);
    let installed = list_all(&[]);
    let family = |name: &str| Identifier::StoreFamily(name.into());
    for (system, identifier, expected) in [
        (System::Windows, family("Acme.Draw_0123456789abc"), 1),
        (System::Windows, family("Acme.Draw"), 0),
        (System::Windows, family("windows_ie_ac_001"), 0),
        (System::Linux, Identifier::SnapName("Draw it".into()), 0),
        (System::Linux, Identifier::FlatpakId("draw".into()), 0),
        (System::MacOs, name_bundle("Draw"), 0),
    ] {
        let leftovers = find(&home, system, &identifier, &installed);
        assert_eq!(leftovers.found.len(), expected, "{identifier:?}");
        assert_eq!(leftovers.left_alone, []);
    }
}
