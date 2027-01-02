use super::fixtures::{
    TestHome, list_all, list_one, make_bundle, make_flatpak, make_snap, make_store_application,
};
use crate::applications::Application;
use crate::providers::uninstall::{LeftoverKind, Tie, WhenItGoes, list_places};
use crate::safety::System;

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];
const WHO_MAY_BE_ASKED: [&str; 6] = [
    "https://developer.apple.com/",
    "https://docs.flatpak.org/",
    "https://github.com/WebKit/WebKit/",
    "https://learn.microsoft.com/",
    "https://snapcraft.io/docs/",
    "launchd.plist(5)",
];

fn check(system: System, application: &Application, expected: &[(&str, LeftoverKind)]) {
    let files: Vec<String> = expected
        .iter()
        .map(|(place, kind)| match kind {
            LeftoverKind::Settings => (*place).to_string(),
            _ => format!("{place}/file"),
        })
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let home = TestHome::with(&files);
    let installed = list_one(application);
    let found = home.list(system, application, &installed);
    let expected: Vec<(String, LeftoverKind)> = expected
        .iter()
        .map(|(place, kind)| ((*place).to_string(), *kind))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn every_row_names_the_page_that_gives_its_place() {
    for system in SYSTEMS {
        for place in list_places(system) {
            let is_known = |site: &&str| place.source.starts_with(*site);
            assert!(WHO_MAY_BE_ASKED.iter().any(is_known), "{place:?}");
            assert_eq!(place.path.matches("{}").count(), 1, "{place:?}");
            let starts = ["~/", "%LOCALAPPDATA%/", "/var/"];
            assert!(starts.iter().any(|start| place.path.starts_with(start)));
            let is_an_agent = place.kind == LeftoverKind::Agent;
            assert_eq!(is_an_agent, place.tie == Tie::Program);
        }
    }
}

#[test]
fn every_row_is_written_here_too() {
    let rows = SYSTEMS.map(|system| {
        let paths = list_places(system).iter().map(|place| place.path);
        paths.collect::<Vec<_>>()
    });
    assert_eq!(
        rows[0],
        [
            "~/.var/app/{}/cache",
            "~/.var/app/{}",
            "~/snap/{}",
            "/var/snap/{}"
        ]
    );
    assert_eq!(
        rows[1],
        [
            "~/Library/Caches/{}",
            "~/Library/Preferences/{}.plist",
            "~/Library/Application Support/{}",
            "~/Library/Containers/{}",
            "~/Library/Application Scripts/{}",
            "~/Library/WebKit/{}",
            "~/Library/LaunchAgents/{}",
        ]
    );
    assert_eq!(rows[2], ["%LOCALAPPDATA%/Packages/{}"]);
}

#[test]
fn the_places_of_a_bundle_are_found() {
    check(
        System::MacOs,
        &make_bundle("Draw", "com.acme.draw"),
        &[
            ("Library/Caches/com.acme.draw", LeftoverKind::Cache),
            (
                "Library/Preferences/com.acme.draw.plist",
                LeftoverKind::Settings,
            ),
            (
                "Library/Application Support/com.acme.draw",
                LeftoverKind::Data,
            ),
            ("Library/Containers/com.acme.draw", LeftoverKind::Data),
            (
                "Library/Application Scripts/com.acme.draw",
                LeftoverKind::Data,
            ),
            ("Library/WebKit/com.acme.draw", LeftoverKind::Data),
        ],
    );
}

#[test]
fn the_places_of_linux_are_found() {
    check(
        System::Linux,
        &make_flatpak(false, "org.acme.Draw"),
        &[
            (".var/app/org.acme.Draw/cache", LeftoverKind::Cache),
            (".var/app/org.acme.Draw", LeftoverKind::Data),
        ],
    );
    check(
        System::Linux,
        &make_snap("draw"),
        &[("snap/draw", LeftoverKind::Data)],
    );
}

#[test]
fn the_place_of_a_store_application_is_found() {
    let family = "Acme.Draw_0123456789abc";
    let place = format!("AppData/Local/Packages/{family}");
    check(
        System::Windows,
        &make_store_application(family),
        &[(&place, LeftoverKind::Data)],
    );
}

#[test]
fn what_goes_with_its_application_says_so() {
    let home = TestHome::with(&[
        "snap/draw/file",
        ".var/app/org.acme.Draw/file",
        "AppData/Local/Packages/Acme.Draw_0123456789abc/file",
    ]);
    for (system, application, expected) in [
        (
            System::Linux,
            make_snap("draw"),
            WhenItGoes::WithTheApplicationButASnapshotStays { days: 30 },
        ),
        (
            System::Linux,
            make_flatpak(true, "org.acme.Draw"),
            WhenItGoes::OnlyWhenChosen,
        ),
        (
            System::Windows,
            make_store_application("Acme.Draw_0123456789abc"),
            WhenItGoes::WithTheApplication,
        ),
    ] {
        let leftovers = home.find(system, &application, &list_one(&application));
        assert_eq!(leftovers.found[0].goes, expected);
    }
}

#[test]
fn an_application_is_never_looked_for_in_the_places_of_another_system() {
    let home = TestHome::with(&[
        "snap/draw/file",
        ".var/app/com.acme.draw/file",
        "Library/Caches/com.acme.draw/file",
    ]);
    let bundle = make_bundle("Draw", "com.acme.draw");
    let snap = make_snap("draw");
    let installed = list_all(&[bundle.clone(), snap.clone()]);
    assert_eq!(home.list(System::Linux, &bundle, &installed), []);
    assert_eq!(home.list(System::MacOs, &snap, &installed), []);
    assert_eq!(home.list(System::Windows, &bundle, &installed), []);
}

#[test]
fn what_cannot_be_tied_by_a_page_is_never_offered() {
    let home = TestHome::with(&[
        "Library/Preferences/ByHost/com.acme.draw.00000000-0000-0000-0000-000000000000.plist",
        "Library/com.acme.draw/file",
    ]);
    let draw = make_bundle("Draw", "com.acme.draw");
    let notes = make_bundle("Notes", "com.acme.notes");
    let installed = list_all(&[draw.clone(), notes]);
    assert_eq!(
        home.find(System::MacOs, &draw, &installed),
        Default::default()
    );
}
