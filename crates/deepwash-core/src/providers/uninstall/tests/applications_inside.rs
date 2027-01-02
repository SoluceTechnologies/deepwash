use super::fixtures::{TestHome, list_all, list_one, make_bundle, make_flatpak, make_snap};
use crate::applications::{Application, Source};
use crate::providers::uninstall::SearchedElsewhere;
use crate::safety::System;

const LAUNCHER: &str = "com.acme.launcher";

fn place_game(home: &TestHome, place: &str) -> Application {
    Application {
        place: Some(home.home.path(place)),
        ..make_bundle("Game", "org.game")
    }
}

#[test]
fn a_folder_that_is_or_holds_an_installed_application_stays() {
    for (place, game) in [
        ("Library/Application Support/com.acme.launcher", "/Game.app"),
        ("Library/Application Support/com.acme.launcher", ""),
        ("Library/Caches/com.acme.launcher", "/a/b/Game.app"),
    ] {
        let home = TestHome::with(&[&format!("{place}/Game.app/a")]);
        let launcher = make_bundle("Launcher", LAUNCHER);
        let game = place_game(&home, &format!("{place}{game}"));
        let mut installed = list_one(&launcher);
        installed.others = vec![game.clone()];
        let elsewhere = SearchedElsewhere {
            found: vec![game.clone()],
            ..SearchedElsewhere::default()
        };
        let alone = list_one(&launcher);
        for leftovers in [
            home.find(System::MacOs, &launcher, &installed),
            home.find_with(System::MacOs, &launcher, &alone, Some(&elsewhere)),
        ] {
            assert_eq!(leftovers.found, []);
            let reasons = home.read_reasons(&leftovers);
            assert_eq!(reasons[0].0, place);
            assert!(reasons[0].1.contains("'Game'"));
        }
    }
}

#[test]
fn an_application_beside_a_folder_keeps_nothing() {
    let home = TestHome::with(&["Library/Caches/com.acme.launcher/file"]);
    let launcher = make_bundle("Launcher", LAUNCHER);
    let game = place_game(&home, "Library/Caches/com.acme.launcher2/Game.app");
    let installed = list_all(&[launcher.clone(), game]);
    assert_eq!(home.list(System::MacOs, &launcher, &installed).len(), 1);
}

#[test]
fn a_program_that_a_desktop_entry_names_keeps_the_folder_around_it() {
    for (application, place) in [
        (
            make_flatpak(true, "org.acme.Draw"),
            ".var/app/org.acme.Draw/data/tool",
        ),
        (make_snap("draw"), "snap/draw/common/tool"),
    ] {
        let home = TestHome::with(&[place]);
        let mut installed = list_one(&application);
        installed.others = vec![Application {
            place: Some(home.home.path(place)),
            ..Application::new(Source::DesktopEntry, "Tool".into())
        }];
        let leftovers = home.find(System::Linux, &application, &installed);
        assert_eq!(leftovers.found, []);
        assert!(home.read_reasons(&leftovers)[0].1.contains("'Tool'"));
    }
}

#[cfg(unix)]
#[test]
fn a_program_behind_a_link_keeps_the_folder_around_it() {
    use crate::safety::tests::fixtures::link_to_folder;
    let home = TestHome::with(&["snap/draw/common/tool", "bin/other"]);
    link_to_folder(
        &home.home.path("snap/draw/common/tool"),
        &home.home.path("bin/tool"),
    );
    let draw = make_snap("draw");
    let mut installed = list_one(&draw);
    installed.others = vec![Application {
        place: Some(home.home.path("bin/tool")),
        ..Application::new(Source::DesktopEntry, "Tool".into())
    }];
    let leftovers = home.find(System::Linux, &draw, &installed);
    assert_eq!(leftovers.found, []);
}
