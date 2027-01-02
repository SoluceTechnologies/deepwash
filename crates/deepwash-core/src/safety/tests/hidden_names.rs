use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{
    GateOptions, TemporaryHome, describe_folder, link_to_folder, read_cleared_path,
};
use crate::model::Target;
use crate::safety::Refusal;
use crate::safety::link_chain::list_spellings;

fn link(home: &TemporaryHome, target: &Path, relative: &str) -> PathBuf {
    let link = home.path(relative);
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    link_to_folder(target, &link);
    link
}

fn assert_protected(home: &TemporaryHome, path: &Path) {
    let root = home.dirs.home.parent().unwrap();
    let outcome = home.open_gate().check(&describe_folder(path, root));
    assert!(
        matches!(outcome, Err(Refusal::Protected { .. })),
        "{} {outcome:?}",
        path.display()
    );
}

#[test]
fn a_protected_name_that_is_a_link_protects_what_is_reached_through_it() {
    for name in [".ssh", ".gnupg", ".aws", ".SSH"] {
        let home = TemporaryHome::new();
        let data = home.create_folder("data/keys");
        home.create_folder("data/keys/old/deep");
        let backup = link(&home, &data, &format!("backup/{name}"));
        assert_protected(&home, &backup.join("old"));
        assert_protected(&home, &backup.join("old/deep"));
    }
}

#[test]
fn a_protected_name_in_the_middle_of_a_chain_of_links_is_found() {
    let home = TemporaryHome::new();
    let data = home.create_folder("data/keys");
    home.create_folder("data/keys/old");
    let hidden = link(&home, &data, "backup/copy/.ssh");
    let first = link(&home, &hidden, "projects/first");
    let second = link(&home, &first, "projects/second");
    for start in [hidden, first, second] {
        assert_protected(&home, &start.join("old"));
    }
}

#[cfg(unix)]
#[test]
fn a_relative_link_through_a_protected_name_is_found() {
    let home = TemporaryHome::new();
    home.create_folder("data/keys/old");
    link(&home, Path::new("../data/keys"), "backup/.ssh");
    let project = link(&home, Path::new("../backup/x/../.ssh"), "projects/app");
    home.create_folder("backup/x");
    assert_protected(&home, &project.join("old"));
}

#[test]
fn a_protected_folder_in_the_middle_of_a_chain_of_links_is_found() {
    let home = TemporaryHome::new();
    let data = home.create_folder("data/passwords");
    home.create_folder("data/passwords/old");
    let gate = home.open_gate();
    let store = link(&home, &data, ".password-store/work");
    let project = link(&home, &store, "projects/app");
    let item = home.describe(&project.join("old"));
    assert!(matches!(gate.check(&item), Err(Refusal::Protected { .. })));
}

#[test]
fn a_kept_folder_protects_what_is_reached_through_a_link_inside_it() {
    let home = TemporaryHome::new();
    let data = home.create_folder("data/work");
    let target = home.create_folder("data/work/target");
    let kept = home.create_folder("projects/kept");
    let project = link(&home, &data, "projects/kept/app");
    let gate = home.build_gate(GateOptions {
        keep: vec![kept],
        ..GateOptions::default()
    });
    let through_the_link = home.describe(&project.join("target"));
    assert!(matches!(
        gate.check(&through_the_link),
        Err(Refusal::Kept { .. })
    ));
    assert!(gate.check(&home.describe(&target)).is_ok());
}

#[test]
fn a_scanned_folder_named_through_a_protected_name_is_refused() {
    let home = TemporaryHome::new();
    let data = home.create_folder("data/keys");
    let old = home.create_folder("data/keys/old");
    let root = link(&home, &data, "backup/.ssh");
    let item = describe_folder(&old, &root);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn an_ordinary_chain_of_links_stays_usable() {
    let home = TemporaryHome::new();
    let work = home.create_folder("data/work");
    let target = home.create_folder("data/work/target");
    let first = link(&home, &work, "projects/first");
    let second = link(&home, &first, "projects/second");
    let item = home.describe(&second.join("target"));
    assert_eq!(read_cleared_path(&home.open_gate(), &item), target);
}

#[test]
fn every_spelling_keeps_the_steps_that_follow_a_link() {
    let home = TemporaryHome::new();
    let real = home.create_folder("data/work/app/target");
    let second = link(&home, &home.path("data"), "links/second");
    let first = link(&home, &second.join("work"), "links/first");
    let spellings = list_spellings(&first.join("app/target")).unwrap();
    let expected = [
        first.join("app/target"),
        first.join("app/target"),
        second.join("work/app/target"),
        real,
    ];
    assert_eq!(spellings, expected);
}

#[test]
fn links_that_lead_to_each_other_are_refused() {
    let home = TemporaryHome::new();
    let target = home.create_folder("projects/app/target");
    let mut item = home.describe(&target);
    let first = link(&home, &home.path("projects/second"), "projects/first");
    link(&home, &first, "projects/second");
    if let Target::Path { path, .. } = &mut item.target {
        *path = first.join("target");
    }
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::UnresolvedParent { .. })
    ));
}

#[cfg(unix)]
fn create_link_that_goes_up_and_down(home: &TemporaryHome, folder: &str) -> PathBuf {
    let data = home.create_folder("data/pw");
    home.create_folder("data/pw/t");
    home.create_folder("projects/b/x");
    link(home, &data, &format!("{folder}/w/link"));
    let target = format!("../b/x/../../../{folder}/w/link");
    link(home, Path::new(&target), "projects/p/dd").join("t")
}

#[cfg(unix)]
#[test]
fn steps_up_in_the_middle_of_a_link_do_not_hide_a_protected_folder() {
    let home = TemporaryHome::new();
    let item = create_link_that_goes_up_and_down(&home, ".password-store");
    assert_protected(&home, &item);
}

#[cfg(unix)]
#[test]
fn steps_up_in_the_middle_of_a_link_do_not_hide_a_kept_folder() {
    let home = TemporaryHome::new();
    let item = create_link_that_goes_up_and_down(&home, "projects/kept");
    let gate = home.build_gate(GateOptions {
        keep: vec![home.path("projects/kept")],
        ..GateOptions::default()
    });
    assert!(matches!(
        gate.check(&home.describe(&item)),
        Err(Refusal::Kept { .. })
    ));
}
