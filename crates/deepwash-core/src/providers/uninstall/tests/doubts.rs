use super::fixtures::{TestHome, list_one, make_bundle, make_snap};
use crate::providers::uninstall::LeftoverKind;
use crate::safety::System;

#[test]
fn what_another_copy_would_lose_is_said() {
    let app = make_bundle("App", "com.acme.app");
    let home = TestHome::with(&[
        "Library/Caches/com.acme.app/file",
        "Library/Application Support/com.acme.app/file",
        "Library/Preferences/com.acme.app.plist",
        "snap/draw/file",
    ]);
    let leftovers = home.find(System::MacOs, &app, &list_one(&app));
    let cautions = leftovers.found.iter().map(|found| {
        let says_it = found
            .caution
            .is_some_and(|why| why.contains("another copy"));
        (found.kind, says_it)
    });
    let expected = [
        (LeftoverKind::Cache, false),
        (LeftoverKind::Settings, true),
        (LeftoverKind::Data, true),
    ];
    assert_eq!(cautions.collect::<Vec<_>>(), expected);
    let draw = make_snap("draw");
    let leftovers = home.find(System::Linux, &draw, &list_one(&draw));
    let caution = leftovers.found[0].caution.unwrap();
    assert!(caution.contains("every account"));
}

#[test]
fn the_identifier_that_a_packaging_program_gives_ties_nothing() {
    for identifier in [
        "com.github.Electron",
        "com.electron.draw",
        "com.Example.draw",
        "com.tauri.dev",
        "org.pythonmac.unspecified.Draw",
    ] {
        let home = TestHome::with(&[&format!("Library/Caches/{identifier}/file")]);
        let app = make_bundle("App", identifier);
        let leftovers = home.find(System::MacOs, &app, &list_one(&app));
        assert_eq!(leftovers.found, [], "{identifier}");
        assert!(home.read_reasons(&leftovers)[0].1.contains("packaging"));
    }
    let home = TestHome::with(&["Library/Caches/com.github.ElectronDraw/file"]);
    let app = make_bundle("App", "com.github.ElectronDraw");
    assert_eq!(home.list(System::MacOs, &app, &list_one(&app)).len(), 1);
}
