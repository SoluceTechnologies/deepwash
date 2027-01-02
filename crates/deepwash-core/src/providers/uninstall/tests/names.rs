use super::fixtures::{TestHome, list_all, list_one, make_bundle, make_bundle_inside};
use crate::applications::{Application, Identifier, Installed};
use crate::providers::uninstall::{Leftover, LeftoverKind, Tie};
use crate::safety::System;

const FOLDER: &str = "Library/Application Support/Draw";

fn make_named(name: &str, identifier: &str, name_in_information: &str) -> Application {
    Application {
        name_in_information: Some(name_in_information.into()),
        ..make_bundle(name, identifier)
    }
}

fn is_offered(application: &Application, installed: &Installed) -> bool {
    let home = TestHome::with(&["Library/Application Support/Draw/file"]);
    let leftovers = home.find(System::MacOs, application, installed);
    let expected = Leftover {
        path: home.home.path(FOLDER),
        kind: LeftoverKind::Data,
        tie: Tie::NameInInformation,
    };
    assert!(leftovers.found.is_empty() || leftovers.found == [expected]);
    leftovers.found.len() + leftovers.left_alone.len() <= 1 && !leftovers.found.is_empty()
}

#[test]
fn a_name_alone_offers_nothing() {
    let draw = make_bundle("Draw", "com.acme.studio");
    assert!(!is_offered(&draw, &list_one(&draw)));
}

#[test]
fn a_name_that_the_information_file_gives_is_offered_as_data() {
    let draw = make_named("Renamed by hand", "com.acme.studio", "Draw");
    assert!(is_offered(&draw, &list_one(&draw)));
    let other = make_named("Notes", "com.acme.notes", "Notes");
    let mut installed = list_all(&[draw.clone(), other]);
    installed.others = vec![make_bundle_inside(&draw, "Draw Helper", "com.acme.helper")];
    assert!(is_offered(&draw, &installed));
}

#[test]
fn a_name_that_another_application_may_use_stays() {
    let draw = make_named("Studio", "com.acme.studio", "Draw");
    let cask = Application {
        identifiers: vec![Identifier::Package("draw-tools".into())],
        place: None,
        ..make_bundle("Tools", "org.tools")
    };
    for other in [
        make_bundle("draw", "org.other"),
        make_bundle("Draw Nightly", "org.other"),
        make_named("Other", "org.other", "Draw"),
        make_named("Other", "org.other", "DRAW 2"),
        make_bundle("Other", "com.draw.viewer"),
        make_bundle("Other", "org.other.Draw"),
        cask,
    ] {
        let installed = list_all(&[draw.clone(), other.clone()]);
        assert!(!is_offered(&draw, &installed), "{other:?}");
        let mut installed = list_one(&draw);
        installed.others = vec![other.clone()];
        assert!(!is_offered(&draw, &installed), "{other:?}");
    }
}

#[test]
fn a_name_that_may_be_the_one_of_the_maker_stays() {
    for identifier in ["com.draw.studio", "com.draw.draw", "draw.studio"] {
        let draw = make_named("Draw", identifier, "Draw");
        assert!(!is_offered(&draw, &list_one(&draw)), "{identifier}");
    }
    let draw = make_named("Draw", "com.acme.draw", "Draw");
    assert!(is_offered(&draw, &list_one(&draw)));
}

#[test]
fn a_name_is_offered_only_when_the_identifier_is_beyond_doubt() {
    let draw = make_named("Draw", "com.acme.studio", "Draw");
    let mut installed = list_one(&draw);
    installed.readable_traces.clear();
    assert!(!is_offered(&draw, &installed));
    let helper = make_bundle("Other", "com.acme.studio.helper");
    assert!(!is_offered(&draw, &list_all(&[draw.clone(), helper])));
    let copy = make_bundle("Other", "com.acme.studio");
    assert!(!is_offered(&draw, &list_all(&[draw.clone(), copy])));
}

#[test]
fn a_name_that_looks_like_an_identifier_or_a_path_stays() {
    let home = TestHome::with(&[
        "Library/Application Support/org.other.notes/file",
        "Library/Application Support/com.apple.TCC/file",
        "Library/Preferences/file",
    ]);
    for name in [
        "org.other.notes",
        "com.apple.TCC",
        "../Preferences",
        "..",
        "",
    ] {
        let draw = make_named("Draw", "com.acme.studio", name);
        let installed = list_one(&draw);
        assert_eq!(home.list(System::MacOs, &draw, &installed), [], "{name}");
    }
}

#[test]
fn a_name_that_the_disk_may_write_in_another_way_stays() {
    for folder in ["Caf\u{e9}", "Cafe\u{301}"] {
        let home = TestHome::with(&[&format!("Library/Application Support/{folder}/file")]);
        let other = make_named("Other", "org.other", "Cafe\u{301}");
        let coffee = make_named("Coffee", "com.acme.studio", "Caf\u{e9}");
        for installed in [list_one(&coffee), list_all(&[coffee.clone(), other])] {
            assert_eq!(home.list(System::MacOs, &coffee, &installed), []);
        }
    }
}
