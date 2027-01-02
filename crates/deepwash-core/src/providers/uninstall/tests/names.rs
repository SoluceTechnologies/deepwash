use super::fixtures::{TestHome, list_one, make_bundle};
use crate::applications::Application;
use crate::providers::uninstall::Leftovers;
use crate::safety::System;

fn make_named(identifier: &str, name_in_information: &str) -> Application {
    Application {
        name_in_information: Some(name_in_information.into()),
        ..make_bundle("Draw", identifier)
    }
}

#[test]
fn a_folder_is_never_tied_by_its_name_alone() {
    let home = TestHome::with(&["Library/Application Support/Syncthing/key.pem"]);
    let syncthing = make_named("com.github.xor-gate.syncthing-macosx", "Syncthing");
    let leftovers = home.find(System::MacOs, &syncthing, &list_one(&syncthing));
    assert_eq!(leftovers.found, []);
    let reasons = home.read_reasons(&leftovers);
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0].0, "Library/Application Support/Syncthing");
    assert!(reasons[0].1.contains("only its name"));
}

#[test]
fn a_name_that_is_the_identifier_takes_nothing_away_from_it() {
    let place = "Library/Application Support/com.acme.draw";
    let home = TestHome::with(&[&format!("{place}/file")]);
    let draw = make_named("com.acme.draw", "com.acme.draw");
    let leftovers = home.find(System::MacOs, &draw, &list_one(&draw));
    assert_eq!(leftovers.found[0].path, home.home.path(place));
    assert_eq!(leftovers.left_alone, []);
}

#[test]
fn a_name_that_is_a_path_mentions_nothing() {
    let home = TestHome::with(&[
        "Library/Preferences/file",
        "Library/Application Support/a/b",
    ]);
    for name in ["../Preferences", "..", "", "a/b", ".hidden"] {
        let draw = make_named("com.acme.draw", name);
        let leftovers = home.find(System::MacOs, &draw, &list_one(&draw));
        assert_eq!(leftovers, Leftovers::default(), "{name}");
    }
}

#[test]
fn a_group_container_with_the_identifier_is_mentioned_and_never_offered() {
    let home = TestHome::with(&[
        "Library/Group Containers/ABCDE12345.com.acme.draw/file",
        "Library/Group Containers/group.com.Acme.Draw/file",
        "Library/Group Containers/com.acme.draw/file",
        "Library/Group Containers/ABCDE12345.com.acme.draw.other/file",
        "Library/Group Containers/ABCDE12345.xcom.acme.draw/file",
        "Library/Group Containers/ABCDE12345.acme/file",
    ]);
    let draw = make_bundle("Draw", "com.acme.draw");
    let leftovers = home.find(System::MacOs, &draw, &list_one(&draw));
    assert_eq!(leftovers.found, []);
    let mut names: Vec<String> = home
        .read_reasons(&leftovers)
        .into_iter()
        .map(|(place, why)| {
            assert!(why.contains("may share it"));
            place.trim_start_matches("Library/Group Containers/").into()
        })
        .collect();
    names.sort();
    let expected = [
        "ABCDE12345.com.acme.draw",
        "com.acme.draw",
        "group.com.Acme.Draw",
    ];
    assert_eq!(names, expected);
}
