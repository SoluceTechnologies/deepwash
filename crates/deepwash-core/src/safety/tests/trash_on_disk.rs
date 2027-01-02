use std::fs;

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder, with_method};
use crate::model::Method;
use crate::safety::Refusal;

#[test]
fn the_real_trash_is_cleared_to_be_emptied_and_for_nothing_else() {
    let home = TemporaryHome::new();
    let trash = home.create_folder(".Trash");
    let documents = home.create_folder("Documents");
    home.create_file(".Trash/letter");
    let gate = home.open_gate();
    for method in [Method::Delete, Method::EmptyContents, Method::Trash] {
        let answer = gate.check(&with_method(home.describe(&trash), method));
        let is_opened = method == Method::EmptyContents && cfg!(target_os = "macos");
        assert_eq!(answer.is_ok(), is_opened, "{method:?} {answer:?}");
        let refusal = gate.check(&with_method(home.describe(&documents), method));
        assert!(matches!(refusal, Err(Refusal::Protected { .. })));
    }
}

#[test]
fn a_kept_or_linked_trash_and_one_that_holds_secrets_stay() {
    let home = TemporaryHome::new();
    let trash = home.create_folder(".Trash");
    let item = with_method(home.describe(&trash), Method::EmptyContents);
    let keeping = home.build_gate(GateOptions {
        keep: vec![trash.join("kept")],
        ..GateOptions::default()
    });
    assert!(keeping.check(&item).is_err());
    let secrets = home.create_folder(".Trash/.ssh");
    assert!(home.open_gate().check(&item).is_err());
    fs::remove_dir(secrets).unwrap();
    let documents = home.create_folder("Documents");
    fs::remove_dir(&trash).unwrap();
    link_to_folder(&documents, &trash);
    let item = with_method(home.describe(&trash), Method::EmptyContents);
    assert!(home.open_gate().check(&item).is_err());
}
