use super::fixtures::{
    TestHome, list_all, list_one, make_bundle, make_bundle_inside, make_flatpak, make_snap,
};
use crate::applications::{Application, Installed, Locked, Marking};
use crate::providers::uninstall::{LeftoverKind, Leftovers};
use crate::safety::System;

const CACHE: &str = "Library/Caches/com.acme.app";
const DATA: &str = "Library/Application Support/com.acme.app";

fn make_home() -> TestHome {
    let mut files = Vec::new();
    for identifier in [
        "com.acme.app",
        "com.acme.app2",
        "com.acme.app.helper",
        "com.acme.ap",
        "com.acme",
        "app",
    ] {
        files.push(format!("Library/Caches/{identifier}/file"));
        files.push(format!("Library/Application Support/{identifier}/file"));
    }
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    TestHome::with(&files)
}

fn list(application: &Application, installed: &Installed) -> Vec<(String, LeftoverKind)> {
    make_home().list(System::MacOs, application, installed)
}

fn expect_everything() -> Vec<(String, LeftoverKind)> {
    vec![
        (CACHE.into(), LeftoverKind::Cache),
        (DATA.into(), LeftoverKind::Data),
    ]
}

fn expect_the_cache_only() -> Vec<(String, LeftoverKind)> {
    vec![(CACHE.into(), LeftoverKind::Cache)]
}

#[test]
fn an_identifier_that_begins_like_another_is_not_it() {
    let app = make_bundle("App", "com.acme.app");
    assert_eq!(list(&app, &list_one(&app)), expect_everything());
    let second = make_bundle("App 2", "com.acme.app2");
    let installed = list_all(&[app.clone(), second]);
    assert_eq!(list(&app, &installed), expect_everything());
    let shorter = make_bundle("Ap", "com.acme.ap");
    let installed = list_all(&[app.clone(), shorter]);
    assert_eq!(list(&app, &installed), expect_everything());
}

#[test]
fn an_identifier_below_the_one_of_another_application_gives_caches_only() {
    let app = make_bundle("App", "com.acme.app");
    for other in ["com.acme.app.helper", "COM.ACME", "com.acme"] {
        let installed = list_all(&[app.clone(), make_bundle("Other", other)]);
        assert_eq!(list(&app, &installed), expect_the_cache_only(), "{other}");
    }
}

#[test]
fn a_helper_inside_its_own_bundle_is_no_other_application() {
    let app = make_bundle("App", "com.acme.app");
    let mut installed = list_one(&app);
    installed.others = vec![
        make_bundle_inside(&app, "Helper", "com.acme.app.helper"),
        make_bundle_inside(&app, "App", "com.acme.app"),
    ];
    assert_eq!(list(&app, &installed), expect_everything());
}

#[test]
fn data_shared_with_another_copy_stays() {
    let app = make_bundle("App", "com.acme.app");
    for identifier in ["com.acme.app", "com.Acme.App", "COM.ACME.APP"] {
        let beta = make_bundle("App Beta", identifier);
        let installed = list_all(&[app.clone(), beta.clone()]);
        assert_eq!(list(&app, &installed), [], "{identifier}");
        let home = make_home();
        let leftovers = home.find(System::MacOs, &app, &installed);
        let reasons = home.read_reasons(&leftovers);
        assert_eq!(reasons.len(), 2);
        assert!(reasons.iter().all(|(_, why)| why.contains("'App Beta'")));
    }
}

#[test]
fn an_identifier_that_only_a_part_of_another_bundle_has_stays() {
    let app = make_bundle("App", "com.acme.app");
    let suite = make_bundle("Suite", "com.acme.suite");
    let mut installed = list_all(&[app.clone(), suite.clone()]);
    installed.others = vec![make_bundle_inside(&suite, "App", "com.acme.App")];
    assert_eq!(list(&app, &installed), []);
}

#[test]
fn a_bundle_that_claims_the_identifier_of_another_one_gets_nothing() {
    let app = make_bundle("App", "com.acme.app");
    let liar = make_bundle("Liar", "com.acme.app");
    let installed = list_all(&[app.clone(), liar.clone()]);
    assert_eq!(list(&liar, &installed), []);
    assert_eq!(list(&app, &installed), []);
    let named_so = Application {
        name_in_information: Some("com.acme.app".into()),
        ..make_bundle("Real", "org.real")
    };
    let installed = list_all(&[liar.clone(), named_so]);
    assert_eq!(list(&liar, &installed), []);
}

#[test]
fn an_application_without_a_place_is_not_taken_for_the_same_bundle() {
    let app = Application {
        place: None,
        ..make_bundle("App", "com.acme.app")
    };
    let other = Application {
        place: None,
        ..make_bundle("Other", "com.acme.app")
    };
    assert_eq!(list(&app, &list_one(&app)), expect_everything());
    assert_eq!(list(&app, &list_all(&[app.clone(), other])), []);
    assert_eq!(list(&app, &list_all(&[app.clone(), app.clone()])), []);
}

#[test]
fn an_incomplete_list_offers_only_caches() {
    let app = make_bundle("App", "com.acme.app");
    let mut installed = list_one(&app);
    installed.readable_traces.clear();
    assert_eq!(list(&app, &installed), expect_the_cache_only());
    let home = make_home();
    let leftovers = home.find(System::MacOs, &app, &installed);
    let reasons = home.read_reasons(&leftovers);
    assert_eq!(reasons[0].0, DATA);
    assert!(reasons[0].1.contains("not complete"));

    let home = TestHome::with(&[".var/app/org.acme.Draw/cache/file", "snap/draw/file"]);
    let draw = make_flatpak(false, "org.acme.Draw");
    let snap = make_snap("draw");
    let mut installed = list_all(&[draw.clone(), snap.clone()]);
    installed.readable_traces.clear();
    let cache = (".var/app/org.acme.Draw/cache".into(), LeftoverKind::Cache);
    assert_eq!(home.list(System::Linux, &draw, &installed), [cache]);
    assert_eq!(home.list(System::Linux, &snap, &installed), []);
}

#[test]
fn the_places_of_an_application_that_stays_are_named() {
    let app = make_bundle("App", "com.acme.app");
    let mut staying: Vec<Application> = [
        Locked::System("it is needed"),
        Locked::OtherOwner,
        Locked::NoUninstaller,
    ]
    .map(|locked| Application {
        locked: Some(locked),
        ..app.clone()
    })
    .into();
    staying.push(Application {
        marking: Marking::Unknown,
        ..app
    });
    let home = make_home();
    for app in staying {
        let leftovers = home.find(System::MacOs, &app, &list_one(&app));
        assert_eq!(leftovers.found, []);
        let reasons = home.read_reasons(&leftovers);
        let places: Vec<&str> = reasons.iter().map(|(place, _)| place.as_str()).collect();
        assert_eq!(places, [CACHE, DATA]);
        assert!(reasons.iter().all(|(_, why)| why.contains("still there")));
    }
    let home = TestHome::with(&["Library/Caches/com.apple.Draw/file"]);
    let of_apple = make_bundle("Draw", "com.Apple.Draw");
    let found = home.list(System::MacOs, &of_apple, &list_one(&of_apple));
    assert_eq!(found, []);
}

#[test]
fn an_identifier_that_is_a_path_finds_nothing() {
    let home = TestHome::with(&[
        "Library/Caches/inside/file",
        "Documents/file",
        "snap/draw/a/b",
    ]);
    for identifier in [
        "..",
        ".",
        "",
        "../../Documents",
        "inside/file",
        r"inside\file",
        "a:b",
    ] {
        let app = make_bundle("App", identifier);
        let installed = list_one(&app);
        assert_eq!(
            home.find(System::MacOs, &app, &installed),
            Leftovers::default(),
            "{identifier}"
        );
    }
    let snap = make_snap("draw/a");
    let installed = list_one(&snap);
    let found = home.find(System::Linux, &snap, &installed);
    assert_eq!(found, Leftovers::default());
}
