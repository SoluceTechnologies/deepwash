use std::fs;

use super::contents::inspect;
use super::fixtures::{GateOptions, TemporaryHome, link_to_folder, with_method};
use crate::model::{Method, Size};
use crate::platform::metadata;
use crate::safety::Refusal;

const EVERY_METHOD: [Method; 3] = [Method::Delete, Method::EmptyContents, Method::Trash];

#[test]
fn no_method_opens_a_protected_or_a_kept_folder() {
    let home = TemporaryHome::new();
    let kept = home.create_folder("projects/kept");
    let gate = home.build_gate(GateOptions {
        keep: vec![kept.clone()],
        ..GateOptions::default()
    });
    for method in EVERY_METHOD {
        let refusal = gate.check(&with_method(home.describe(&kept), method));
        assert!(matches!(refusal, Err(Refusal::Kept { .. })), "{refusal:?}");
    }
    for place in [
        "Documents",
        ".ssh",
        "projects/app/.ssh",
        "Documents/work/.gnupg",
    ] {
        let folder = home.create_folder(place);
        for method in EVERY_METHOD {
            let refusal = gate.check(&with_method(home.describe(&folder), method));
            assert!(
                matches!(refusal, Err(Refusal::Protected { .. })),
                "{place} {method:?}: {refusal:?}"
            );
        }
    }
}

#[test]
fn the_method_that_was_shown_is_the_one_that_is_cleared() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    for method in EVERY_METHOD {
        let item = with_method(home.describe(&folder), method);
        let cleared = home.open_gate().check(&item).unwrap();
        assert_eq!(cleared.target(), &item.target);
    }
}

#[test]
fn only_a_folder_can_be_emptied() {
    let home = TemporaryHome::new();
    let file = home.create_file("downloads/setup.pkg");
    let folder = home.create_folder("downloads/folder");
    let link = home.path("downloads/link");
    link_to_folder(&folder, &link);
    for place in [file, link] {
        let item = with_method(home.describe(&place), Method::EmptyContents);
        let refusal = home.open_gate().check(&item).unwrap_err();
        assert!(matches!(refusal, Refusal::NotAFolder { .. }), "{refusal}");
        assert!(fs::symlink_metadata(&place).is_ok());
    }
}

#[test]
fn the_size_of_an_emptied_folder_leaves_out_the_folder_itself() {
    let home = TemporaryHome::new();
    let file = home.create_large_file("projects/app/target/debug/app.o");
    let folder = home.path("projects/app/target");
    let gate = home.open_gate();
    let item = with_method(home.describe(&folder), Method::EmptyContents);
    let measured = inspect(&gate, &gate.check(&item).unwrap()).unwrap();
    let expected: u64 = [file.parent().unwrap(), &file]
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .iter()
        .sum();
    let accepted = [Size::Exact(expected), Size::Estimated(expected)];
    assert!(accepted.contains(&measured.size), "{:?}", measured.size);
}
