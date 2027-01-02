use std::sync::Arc;

use super::fixtures::{TestHome, list_one, make_bundle};
use crate::applications::{Application, Installed, Source};
use crate::safety::System;
use crate::safety::tests::fixtures::GateOptions;
use crate::scan::Walker;

const PLACE: &str = "Apps/Launcher";

fn judge(
    home: &TestHome,
    application: &Application,
    installed: &Installed,
    kept: &[&str],
) -> Option<String> {
    let gate = home.home.build_gate(GateOptions {
        keep: kept.iter().map(|place| home.home.path(place)).collect(),
        ..GateOptions::default()
    });
    let walker = Walker::new(Some(1), Arc::clone(&home.mounts)).unwrap();
    let search = home.start_search(System::Windows, installed).unwrap();
    search.find_what_forbids_the_removal(application, &gate, &walker)
}

fn install(home: &TestHome, source: Source, name: &str, place: &str) -> Application {
    Application {
        source,
        place: Some(home.home.path(place)),
        ..make_bundle(name, &format!("com.acme.{name}"))
    }
}

#[test]
fn a_listed_application_inside_the_place_of_another_forbids_its_removal() {
    for source in [Source::Registered, Source::Bundle, Source::Cask] {
        let home = TestHome::with(&["Apps/Launcher/games/Game/file", "Apps/Launcher2/file"]);
        let launcher = install(&home, source, "Launcher", PLACE);
        assert_eq!(judge(&home, &launcher, &list_one(&launcher), &[]), None);
        let mut installed = list_one(&launcher);
        let beside = install(&home, source, "Beside", "Apps/Launcher2");
        installed.applications.push(beside);
        assert_eq!(judge(&home, &launcher, &installed, &[]), None);
        let game = install(&home, source, "Game", "Apps/Launcher/games/Game");
        installed.applications.push(game.clone());
        let why = judge(&home, &launcher, &installed, &[]).unwrap();
        assert!(why.contains("'Game'") && why.contains("Launcher"), "{why}");
        assert_eq!(judge(&home, &game, &installed, &[]), None);
    }
}

#[test]
fn a_part_of_the_same_product_forbids_nothing() {
    let home = TestHome::with(&["Apps/Launcher/part/file"]);
    let launcher = install(&home, Source::Registered, "Launcher", PLACE);
    let mut installed = list_one(&launcher);
    installed.applications.push(Application {
        version: Some("2".into()),
        ..launcher.clone()
    });
    installed.others = vec![
        install(&home, Source::Registered, "Part", "Apps/Launcher/part"),
        install(&home, Source::Registered, "Helper", PLACE),
    ];
    assert_eq!(judge(&home, &launcher, &installed, &[]), None);
}

#[test]
fn another_registered_application_in_the_very_same_folder_forbids_the_removal() {
    let home = TestHome::with(&["Apps/Launcher/file"]);
    let launcher = install(&home, Source::Registered, "Launcher", PLACE);
    let mut installed = list_one(&launcher);
    let other = install(&home, Source::Registered, "Other", PLACE);
    installed.applications.push(other);
    let why = judge(&home, &launcher, &installed, &[]);
    assert!(why.unwrap().contains("'Other'"));
}

#[test]
fn a_kept_folder_inside_the_place_forbids_the_removal() {
    let home = TestHome::with(&["Apps/Launcher/mods/mine/file", "Apps/other/file"]);
    for source in [Source::Registered, Source::Bundle] {
        let launcher = install(&home, source, "Launcher", PLACE);
        let installed = list_one(&launcher);
        let why = judge(&home, &launcher, &installed, &["Apps/Launcher/mods/mine"]);
        assert!(why.unwrap().contains("keep list"));
        assert_eq!(judge(&home, &launcher, &installed, &["Apps/other"]), None);
    }
}

#[test]
fn a_place_that_is_gone_forbids_nothing_and_one_on_a_server_does() {
    let mut home = TestHome::with(&["Apps/other/file"]);
    let launcher = install(&home, Source::Registered, "Launcher", PLACE);
    let installed = list_one(&launcher);
    assert_eq!(judge(&home, &launcher, &installed, &[]), None);
    home.mount(PLACE, true);
    let why = judge(&home, &launcher, &installed, &[]);
    assert!(why.unwrap().contains("on a server"));
}

#[test]
fn a_registered_place_around_the_home_or_a_protected_folder_forbids_the_removal() {
    let home = TestHome::with(&["Documents/letter", "Apps/Launcher/file"]);
    let folder_of_the_home = home.home.dirs.home.parent().unwrap().to_path_buf();
    for (place, is_forbidden) in [
        (home.home.dirs.home.clone(), true),
        (folder_of_the_home, true),
        (home.home.path("Documents"), true),
        (home.home.path("Documents/Launcher"), false),
        (home.home.path(PLACE), false),
    ] {
        std::fs::create_dir_all(&place).unwrap();
        let launcher = Application {
            place: Some(place.clone()),
            ..install(&home, Source::Registered, "Launcher", PLACE)
        };
        let why = judge(&home, &launcher, &list_one(&launcher), &[]);
        let why = why.unwrap_or_default();
        assert_eq!(why.contains("never removes"), is_forbidden, "{place:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_registered_place_that_leads_to_the_home_forbids_the_removal() {
    use crate::safety::tests::fixtures::link_to_folder;

    let home = TestHome::with(&["Apps/other/file"]);
    link_to_folder(&home.home.dirs.home, &home.home.path(PLACE));
    let launcher = install(&home, Source::Registered, "Launcher", PLACE);
    let why = judge(&home, &launcher, &list_one(&launcher), &[]);
    assert!(why.unwrap().contains("never removes"));
}
