use std::path::Path;

use super::fixtures::{GateOptions, TemporaryHome, describe_folder, link_to_folder};
use crate::safety::{Gate, Refusal};

fn is_protected(gate: &Gate, home: &TemporaryHome, path: &Path) -> bool {
    let item = describe_folder(path, home.dirs.home.parent().unwrap());
    matches!(gate.check(&item), Err(Refusal::Protected { .. }))
}

#[test]
fn the_real_folder_behind_a_link_of_the_home_is_protected() {
    let home = TemporaryHome::new();
    let documents = home.create_folder("../data/disk/Documents");
    let inside = home.create_folder("../data/disk/Documents/app/target");
    let beside = home.create_folder("../data/disk/build");
    link_to_folder(&documents, &home.path("Documents"));
    let gate = home.open_gate();
    let real = |path: &Path| std::fs::canonicalize(path).unwrap();
    assert!(is_protected(&gate, &home, &real(&documents)));
    assert!(is_protected(
        &gate,
        &home,
        real(&documents).parent().unwrap()
    ));
    assert!(is_protected(&gate, &home, &home.path("Documents")));
    assert!(!is_protected(&gate, &home, &real(&beside)));
    assert!(!is_protected(&gate, &home, &real(&inside)));
}

#[test]
fn the_entries_of_the_home_of_the_account_are_protected_too() {
    let mut home = TemporaryHome::new();
    let account_home = home.dirs.home.clone();
    let documents = home.create_folder("projects/disk/Documents");
    link_to_folder(&documents, &home.path("Documents"));
    home.dirs.home = home.create_folder("projects/odd");
    let gate = home.build_gate(GateOptions {
        account_home: Some(account_home),
        ..GateOptions::default()
    });
    let item = describe_folder(&documents, documents.parent().unwrap());
    assert!(matches!(gate.check(&item), Err(Refusal::Protected { .. })));
}

#[cfg(unix)]
#[test]
fn a_home_that_cannot_be_listed_gives_no_gate() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::GateError;

    let home = TemporaryHome::new();
    let closed = home.create_folder("projects/closed");
    let set_mode = |mode| fs::set_permissions(&closed, Permissions::from_mode(mode)).unwrap();
    set_mode(0o300);
    let can_be_listed_anyway = fs::read_dir(&closed).is_ok();
    let outcome = home.build_unguarded_gate(GateOptions {
        account_home: Some(closed.clone()),
        ..GateOptions::default()
    });
    set_mode(0o700);
    assert!(can_be_listed_anyway || matches!(outcome, Err(GateError::HomeNotReachable { .. })));
}
