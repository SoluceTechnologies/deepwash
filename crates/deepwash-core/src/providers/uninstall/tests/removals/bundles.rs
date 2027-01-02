use std::fs;

use super::bundle_fixtures::{Bundles, DRAW, PROGRAM};
use crate::applications::Locked;
use crate::journal::Outcome;
use crate::model::{Method, Risk, Size, Target};

#[test]
fn a_bundle_goes_to_the_trash_with_its_identity_checked() {
    let mut bundles = Bundles::new();
    let item = bundles.find("Draw");
    assert_eq!(item.id, bundles.identify());
    assert!(!item.preselected && item.risk == Risk::Costly);
    assert!(matches!(item.size, Size::Exact(1..)), "{:?}", item.size);
    let Target::Path {
        path, root, method, ..
    } = &item.target
    else {
        panic!("{item:?}");
    };
    assert_eq!(*path, bundles.workshop.home.path(DRAW));
    assert_eq!(*root, bundles.workshop.home.path("Applications"));
    assert_eq!(*method, Method::Trash);

    let applied = bundles.apply(|_| {});
    assert_eq!(*applied.outcome(&bundles.identify()), Outcome::Trashed);
    assert!(bundles.in_the_trash().join("Contents/MacOS/draw").exists());
    assert!(!bundles.workshop.home.path(DRAW).exists());
}

#[test]
fn a_bundle_replaced_by_an_update_stays() {
    let mut bundles = Bundles::new();
    let applied = bundles.apply(|bundles| {
        let draw = bundles.workshop.home.path(DRAW);
        fs::rename(&draw, bundles.workshop.home.path("old")).unwrap();
        bundles.workshop.home.create_file(PROGRAM);
    });
    applied.explain_skip(&bundles.identify());
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}

#[test]
fn a_bundle_updated_in_its_place_stays() {
    let mut bundles = Bundles::new();
    let applied = bundles.apply(|bundles| {
        bundles.installed.applications[0].version = Some("2.0".into());
    });
    let why = applied.explain_skip(&bundles.identify());
    assert!(why.contains("after an update"), "{why}");
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}

#[test]
fn two_copies_with_one_identifier_are_two_items() {
    let mut bundles = Bundles::new();
    bundles
        .workshop
        .home
        .create_file("Applications/Draw Beta.app/Contents/MacOS/draw");
    bundles.add("Draw Beta", "com.acme.draw");
    assert_eq!(bundles.scan().items.len(), 2);
    let applied = bundles.apply(|_| {});
    assert_eq!(applied.report.trashed, 1);
    let beta = bundles.workshop.home.path("Applications/Draw Beta.app");
    assert!(beta.exists());
}

#[test]
fn what_belongs_to_another_account_or_to_macos_says_what_to_do() {
    let mut bundles = Bundles::new();
    bundles.installed.applications[0].locked = Some(Locked::OtherOwner);
    assert!(bundles.explain("Draw").contains("in the Finder"));
    bundles.installed.applications[0].locked = Some(Locked::System("it is a part of macOS"));
    assert_eq!(bundles.explain("Draw"), "it is a part of macOS");
}

#[test]
fn a_kept_folder_inside_forbids_the_removal() {
    let mut bundles = Bundles::new();
    let kept = bundles.workshop.home.path("Applications/Draw.app/Contents");
    bundles.workshop.keep.push(kept);
    let why = bundles.explain("Draw");
    assert!(
        why.contains("must stay") && !why.contains("uninstaller"),
        "{why}"
    );
}

#[test]
fn a_bundle_with_parts_that_work_outside_of_it_is_left_to_the_finder() {
    for part in ["SystemExtensions", "LaunchDaemons", "LaunchServices"] {
        let bundles = Bundles::new();
        let folder = format!("{DRAW}/Contents/Library/{part}");
        bundles.workshop.home.create_folder(&folder);
        let why = bundles.explain("Draw");
        assert!(why.contains(part) && why.contains("in the Finder"), "{why}");
    }
}
