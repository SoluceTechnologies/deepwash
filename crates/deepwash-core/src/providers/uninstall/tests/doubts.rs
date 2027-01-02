use super::fixtures::{TestHome, list_one, make_bundle, make_snap};
use crate::applications::SourceProblem;
use crate::providers::uninstall::{LeftoverKind, SearchedElsewhere};
use crate::safety::System;

const CACHE: &str = "Library/Caches/com.acme.app";
const DATA: &str = "Library/Application Support/com.acme.app";

#[test]
fn without_a_search_elsewhere_a_bundle_gives_caches_only() {
    let app = make_bundle("App", "com.acme.app");
    let home = TestHome::with(&[&format!("{CACHE}/file"), &format!("{DATA}/file")]);
    let installed = list_one(&app);
    let partly = SearchedElsewhere {
        unreadable: vec![SourceProblem {
            source: None,
            why: "a disk".into(),
        }],
        ..SearchedElsewhere::default()
    };
    for elsewhere in [None, Some(&partly)] {
        let leftovers = home.find_with(System::MacOs, &app, &installed, elsewhere);
        let cache = (CACHE.to_string(), LeftoverKind::Cache);
        assert_eq!(home.shorten_all(&leftovers), [cache]);
        assert!(home.read_reasons(&leftovers)[0].1.contains("usual folders"));
    }
    let copy = SearchedElsewhere {
        found: vec![make_bundle("Copy", "com.acme.App")],
        ..SearchedElsewhere::default()
    };
    let leftovers = home.find_with(System::MacOs, &app, &installed, Some(&copy));
    assert_eq!(leftovers.found, []);
    let home = TestHome::with(&["snap/draw/file"]);
    let draw = make_snap("draw");
    let leftovers = home.find_with(System::Linux, &draw, &list_one(&draw), None);
    assert_eq!(leftovers.found.len(), 1);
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
