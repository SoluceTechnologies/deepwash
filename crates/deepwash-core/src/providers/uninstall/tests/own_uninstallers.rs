use std::path::Path;

use super::fixtures::{
    TestHome, list_one, make_bundle, make_flatpak, make_snap, make_store_application,
};
use crate::applications::{Application, Source};
use crate::safety::System;

const NOTHING_IS_KEPT: fn(&Path) -> Option<String> = |_| None;

fn install_a_tool(home: &TestHome, place: &str) -> Application {
    Application {
        place: Some(home.home.path(place)),
        ..Application::new(Source::DesktopEntry, "Tool".into())
    }
}

#[test]
fn a_program_inside_what_its_own_uninstaller_deletes_forbids_the_removal() {
    let family = "Acme.Draw_0123456789abc";
    for (system, application, folder, file) in [
        (System::Linux, make_snap("draw"), "snap/draw", "common/tool"),
        (
            System::Windows,
            make_store_application(family),
            "AppData/Local/Packages/Acme.Draw_0123456789abc",
            "LocalCache/tool",
        ),
    ] {
        let place = format!("{folder}/{file}");
        let home = TestHome::with(&[&place]);
        let mut installed = list_one(&application);
        let leftovers = home.find(system, &application, &installed);
        assert_eq!(
            leftovers.find_what_forbids_the_removal(NOTHING_IS_KEPT),
            None
        );
        installed.others = vec![install_a_tool(&home, &place)];
        let leftovers = home.find(system, &application, &installed);
        let why = leftovers.find_what_forbids_the_removal(NOTHING_IS_KEPT);
        let why = why.unwrap().replace('\\', "/");
        assert!(why.contains(folder) && why.contains("'Tool'"), "{why}");
    }
}

#[test]
fn a_kept_folder_that_goes_with_the_application_forbids_the_removal() {
    let home = TestHome::with(&["snap/draw/file"]);
    let draw = make_snap("draw");
    let mut partly_read = list_one(&draw);
    partly_read.readable_traces.clear();
    for installed in [list_one(&draw), partly_read] {
        let leftovers = home.find(System::Linux, &draw, &installed);
        let is_kept = |path: &Path| {
            assert_eq!(path, home.home.path("snap/draw"));
            Some("you keep it".to_string())
        };
        let why = leftovers.find_what_forbids_the_removal(is_kept).unwrap();
        assert!(why.contains("you keep it"), "{why}");
        assert_eq!(
            leftovers.find_what_forbids_the_removal(NOTHING_IS_KEPT),
            None
        );
    }
}

#[test]
fn what_goes_only_when_it_is_chosen_forbids_nothing() {
    for (system, application, place) in [
        (
            System::MacOs,
            make_bundle("Draw", "com.acme.draw"),
            "Library/Caches/com.acme.draw/tool",
        ),
        (
            System::Linux,
            make_flatpak(true, "org.acme.Draw"),
            ".var/app/org.acme.Draw/tool",
        ),
    ] {
        let home = TestHome::with(&[place]);
        let mut installed = list_one(&application);
        installed.others = vec![install_a_tool(&home, place)];
        let leftovers = home.find(system, &application, &installed);
        assert_eq!(leftovers.left_alone.len(), 1);
        let everything_is_kept = |_: &Path| Some("kept".to_string());
        let why = leftovers.find_what_forbids_the_removal(everything_is_kept);
        assert_eq!(why, None);
    }
}

#[test]
fn a_folder_that_was_not_seen_forbids_the_removal_of_a_snap() {
    let draw = make_snap("draw");
    for mounted in ["snap", "snap/draw/common"] {
        let mut home = TestHome::with(&["snap/draw/common/file"]);
        home.mount(mounted, true);
        let leftovers = home.find(System::Linux, &draw, &list_one(&draw));
        let why = leftovers.find_what_forbids_the_removal(NOTHING_IS_KEPT);
        assert!(why.is_some(), "{mounted}");
    }
}

#[cfg(unix)]
#[test]
fn the_protected_folder_of_a_snap_forbids_its_removal() {
    let firefox = make_snap("firefox");
    let home = TestHome::with(&["snap/firefox/common/file"]);
    let leftovers = home.find(System::Linux, &firefox, &list_one(&firefox));
    let why = leftovers.find_what_forbids_the_removal(NOTHING_IS_KEPT);
    let why = why.unwrap();
    assert!(
        why.contains("snap/firefox") && why.contains("never removes"),
        "{why}"
    );
}
