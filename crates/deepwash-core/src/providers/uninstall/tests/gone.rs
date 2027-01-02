use super::fixtures::{TestHome, list_all, make_bundle, make_flatpak, make_snap};
use crate::applications::{Application, Identifier, Installed};
use crate::providers::uninstall::Remnants;
use crate::safety::System;

const CACHE: &str = "Library/Caches/com.acme.draw";

fn find(home: &TestHome, system: System, identifier: &Identifier, all: &Installed) -> Remnants {
    let search = home.start_search(system, all).unwrap();
    search.find_left_by_what_is_gone(identifier)
}

fn list(home: &TestHome, remnants: &Remnants) -> Vec<String> {
    let shown = remnants.shown.iter();
    shown.map(|one| home.shorten(&one.path)).collect()
}

fn name_bundle(identifier: &str) -> Identifier {
    Identifier::BundleId(identifier.into())
}

fn check_that_it_is_refused(place: &str, system: System, identifier: &Identifier, word: &str) {
    let home = TestHome::with(&[place]);
    let remnants = find(&home, system, identifier, &list_all(&[]));
    assert_eq!(remnants.shown, [], "{place}");
    assert_eq!(remnants.left_alone.len(), 1, "{place}");
    let why = &remnants.left_alone[0].why;
    assert!(why.contains(word), "{place}: {why}");
}

#[test]
fn one_search_answers_for_many_identifiers() {
    let home = TestHome::with(&["Library/Caches/com.acme.draw/file"]);
    let installed = list_all(&[make_bundle("Notes", "com.acme.notes")]);
    let search = home.start_search(System::MacOs, &installed).unwrap();
    for (identifier, expected) in [("com.acme.draw", 1), ("com.acme.notes", 0), ("org.none", 0)] {
        let remnants = search.find_left_by_what_is_gone(&name_bundle(identifier));
        assert_eq!(remnants.shown.len(), expected, "{identifier}");
    }
}

#[test]
fn what_is_gone_needs_a_list_without_any_doubt() {
    let home = TestHome::with(&["Library/Caches/com.acme.draw/file"]);
    let draw = name_bundle("com.acme.draw");
    let remnants = find(&home, System::MacOs, &draw, &list_all(&[]));
    assert_eq!(list(&home, &remnants), [CACHE]);
    assert_eq!(remnants.shown[0].identifier, draw);
    assert_eq!(remnants.left_alone, []);
    let mut partly_read = list_all(&[]);
    partly_read.readable_traces.clear();
    let shorter = list_all(&[make_bundle("Acme", "com.acme")]);
    let longer = list_all(&[make_bundle("Helper", "com.acme.draw.helper")]);
    let same = list_all(&[make_bundle("Draw", "com.acme.Draw")]);
    for installed in [partly_read, shorter, longer, same] {
        let remnants = find(&home, System::MacOs, &draw, &installed);
        assert_eq!(remnants.shown, [], "{installed:?}");
        assert_eq!(remnants.left_alone.len(), 1);
    }
}

#[test]
fn a_name_that_holds_an_installed_identifier_is_not_gone() {
    for (identifier, is_shown) in [
        ("group.com.acme.draw", false),
        ("ABCDE12345.com.Acme.draw", false),
        ("ABC.com.acme.draw.cache", false),
        ("com.acme.drawing", true),
        ("group.com.acme", true),
        ("xcom.acme.draw", true),
    ] {
        let home = TestHome::with(&[&format!("Library/Caches/{identifier}/file")]);
        let installed = list_all(&[make_bundle("Draw", "com.acme.draw")]);
        let remnants = find(&home, System::MacOs, &name_bundle(identifier), &installed);
        assert_eq!(remnants.shown.len(), usize::from(is_shown), "{identifier}");
    }
}

#[test]
fn a_part_of_the_system_is_never_gone() {
    for identifier in [
        "com.apple.draw",
        "com.apple",
        "group.com.apple.notes",
        "ABC.COM.Apple.x",
    ] {
        let place = format!("Library/Caches/{identifier}/file");
        let identifier = name_bundle(identifier);
        check_that_it_is_refused(&place, System::MacOs, &identifier, "part of the system");
    }
    let family = "Microsoft.Windows.Search_cw5n1h2txyewy";
    let place = format!("AppData/Local/Packages/{family}/file");
    let identifier = Identifier::StoreFamily(family.into());
    check_that_it_is_refused(&place, System::Windows, &identifier, "part of the system");
    let home = TestHome::with(&["Library/Caches/com.applesauce.draw/file"]);
    let sauce = name_bundle("com.applesauce.draw");
    let remnants = find(&home, System::MacOs, &sauce, &list_all(&[]));
    assert_eq!(remnants.shown.len(), 1);
}

#[test]
fn a_default_identifier_is_never_gone() {
    let identifier = name_bundle("com.electron.draw");
    let place = "Library/Caches/com.electron.draw/file";
    check_that_it_is_refused(place, System::MacOs, &identifier, "packaging");
}

#[test]
fn a_file_is_not_taken_for_the_folder_of_an_application() {
    let identifier = name_bundle("com.acme.draw");
    for place in [
        "Library/Caches/com.acme.draw",
        "Library/WebKit/com.acme.draw",
        "Library/Preferences/com.acme.draw.plist/file",
    ] {
        check_that_it_is_refused(place, System::MacOs, &identifier, "not what");
    }
    let home = TestHome::with(&["Library/Preferences/com.acme.draw.plist"]);
    let remnants = find(&home, System::MacOs, &identifier, &list_all(&[]));
    assert_eq!(remnants.shown.len(), 1);
}

#[test]
fn a_folder_that_snap_did_not_make_is_not_of_a_snap() {
    let draw = Identifier::SnapName("draw".into());
    for files in [
        ["snap/draw/file", "snap/draw/common/file"],
        ["snap/draw/97/file", "snap/draw/file"],
        ["snap/draw/97a/file", "snap/draw/common/file"],
    ] {
        let home = TestHome::with(&files);
        let remnants = find(&home, System::Linux, &draw, &list_all(&[]));
        assert_eq!(remnants.shown, [], "{files:?}");
        assert!(remnants.left_alone[0].why.contains("that snap makes"));
    }
    for made in ["snap/draw/97/file", "snap/draw/current/file"] {
        let home = TestHome::with(&[made, "snap/draw/common/file"]);
        let remnants = find(&home, System::Linux, &draw, &list_all(&[]));
        assert_eq!(list(&home, &remnants), ["snap/draw"]);
    }
}

#[test]
fn what_a_cleanup_rule_names_is_left_to_it() {
    let slack = Identifier::FlatpakId("com.slack.Slack".into());
    let place = ".var/app/com.slack.Slack/config/file";
    check_that_it_is_refused(place, System::Linux, &slack, "cleanup rule");
}

#[test]
fn a_cache_inside_the_data_is_shown_once() {
    let home = TestHome::with(&[".var/app/org.acme.Draw/cache/file"]);
    let draw = Identifier::FlatpakId("org.acme.Draw".into());
    let remnants = find(&home, System::Linux, &draw, &list_all(&[]));
    assert_eq!(list(&home, &remnants), [".var/app/org.acme.Draw"]);
    let installed = list_all(&[make_flatpak(true, "org.acme.Draw")]);
    let remnants = find(&home, System::Linux, &draw, &installed);
    assert_eq!(remnants.shown, []);
}

#[test]
fn an_installed_entry_that_looks_like_the_one_asked_for_still_counts() {
    let home = TestHome::with(&["snap/draw/common/file", "snap/draw/97/file"]);
    let installed = list_all(&[make_snap("draw")]);
    let draw = Identifier::SnapName("draw".into());
    let remnants = find(&home, System::Linux, &draw, &installed);
    assert_eq!(remnants.shown, []);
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
    let family = |name: &str| Identifier::StoreFamily(name.into());
    for (system, identifier, expected) in [
        (System::Windows, family("Acme.Draw_0123456789abc"), 1),
        (System::Windows, family("Acme.Draw"), 0),
        (System::Windows, family("windows_ie_ac_001"), 0),
        (System::Linux, Identifier::SnapName("Draw it".into()), 0),
        (System::Linux, Identifier::FlatpakId("draw".into()), 0),
        (System::MacOs, name_bundle("Draw"), 0),
    ] {
        let remnants = find(&home, system, &identifier, &list_all(&[]));
        assert_eq!(remnants.shown.len(), expected, "{identifier:?}");
        assert_eq!(remnants.left_alone, []);
    }
}

#[test]
fn a_remnant_that_holds_a_program_or_is_an_agent_is_not_shown() {
    let home = TestHome::with(&[
        "Library/Caches/com.acme.draw/Game.app/file",
        "Library/LaunchAgents/com.acme.draw/file",
    ]);
    let game = Application {
        place: Some(home.home.path("Library/Caches/com.acme.draw/Game.app")),
        ..make_bundle("Game", "org.game")
    };
    let draw = name_bundle("com.acme.draw");
    let remnants = find(&home, System::MacOs, &draw, &list_all(&[game]));
    assert_eq!(remnants.shown, []);
    assert_eq!(remnants.left_alone.len(), 1);
    assert!(remnants.left_alone[0].why.contains("'Game'"));
}

#[test]
fn the_beginning_of_an_installed_identifier_is_not_gone() {
    let home = TestHome::with(&[".var/app/org.acme.Draw/config/file"]);
    let draw = Identifier::FlatpakId("org.acme.Draw".into());
    let installed = list_all(&[make_flatpak(true, "org.acme.Draw.Devel")]);
    let remnants = find(&home, System::Linux, &draw, &installed);
    assert_eq!(remnants.shown, []);
    assert!(remnants.left_alone[0].why.contains("begins with this one"));
}
