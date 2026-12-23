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
    let documents = home.create_folder("projects/disk/Documents");
    let inside = home.create_folder("projects/disk/Documents/app/target");
    let beside = home.create_folder("projects/disk/build");
    link_to_folder(&documents, &home.path("Documents"));
    let gate = home.open_gate();
    assert!(is_protected(&gate, &home, &documents));
    assert!(is_protected(&gate, &home, documents.parent().unwrap()));
    assert!(is_protected(&gate, &home, &home.path("Documents")));
    assert!(!is_protected(&gate, &home, &beside));
    assert!(!is_protected(&gate, &home, &inside));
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

#[test]
fn every_link_that_leads_to_an_entry_of_the_home_is_protected() {
    let home = TemporaryHome::new();
    let documents = home.create_folder("projects/disk/Documents");
    home.create_folder("projects/links/deep");
    let last = home.path("projects/links/deep/last");
    let first = home.path("projects/links/first");
    let unrelated = home.path("projects/links/unrelated");
    link_to_folder(&documents, &last);
    link_to_folder(&last, &first);
    link_to_folder(&documents, &unrelated);
    link_to_folder(&first, &home.path("Documents"));
    let gate = home.open_gate();
    for path in [&first, &last, last.parent().unwrap()] {
        assert!(is_protected(&gate, &home, path), "{}", path.display());
    }
    assert!(!is_protected(&gate, &home, &unrelated));
}

#[test]
fn links_of_the_home_that_lead_to_each_other_do_not_block_the_gate() {
    let home = TemporaryHome::new();
    let project = home.create_folder("projects/app/target");
    link_to_folder(&home.path("second"), &home.path("first"));
    link_to_folder(&home.path("first"), &home.path("second"));
    let gate = home.open_gate();
    assert!(is_protected(&gate, &home, &home.path("first")));
    assert!(!is_protected(&gate, &home, &project));
}

#[test]
fn the_links_that_lead_to_a_home_are_protected() {
    let mut home = TemporaryHome::new();
    let real_home = home.dirs.home.clone();
    let create_links_to = |name: &str| {
        let folder = home.create_folder(&format!("projects/{name}/folder"));
        let last = home.create_folder(&format!("projects/{name}")).join("last");
        let first = home.path(&format!("projects/{name}/first"));
        link_to_folder(&folder, &last);
        link_to_folder(&last, &first);
        [first, last]
    };
    let account_links = create_links_to("account");
    let variable_links = create_links_to("variable");
    home.dirs.home = variable_links[0].clone();
    let gate = home.build_gate(GateOptions {
        account_home: Some(account_links[0].clone()),
        ..GateOptions::default()
    });
    for link in account_links.iter().chain(&variable_links) {
        let outcome = gate.check(&describe_folder(link, &real_home));
        let is_refused = matches!(outcome, Err(Refusal::Protected { .. }));
        assert!(is_refused, "{} {outcome:?}", link.display());
    }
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
