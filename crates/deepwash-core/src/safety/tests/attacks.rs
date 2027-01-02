use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{GateOptions, TemporaryHome, describe_folder, link_to_folder};
use crate::model::Target;
use crate::safety::Refusal;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use crate::safety::system::System;

#[test]
fn a_linked_administrator_home_stays_usable() {
    let home = TemporaryHome::new();
    let real = home.create_folder("var/roothome");
    let link = home.path("root");
    link_to_folder(&real, &link);
    let mut folder = ForbiddenFolder::new(System::CURRENT, link.clone(), Reach::Subtree)
        .open_for(vec![ComparablePath::new(System::CURRENT, &real)], true);
    folder.learn_from_disk();
    let project = ComparablePath::new(System::CURRENT, &real.join("app/target"));
    assert_eq!(folder.find_overlap_by_path(&project, &project), None);

    let mut folder = ForbiddenFolder::new(System::CURRENT, link, Reach::Subtree)
        .open_for(vec![ComparablePath::new(System::CURRENT, &real)], false);
    folder.learn_from_disk();
    assert_eq!(
        folder.find_overlap_by_path(&project, &project),
        Some(Overlap::Inside)
    );
}

#[test]
fn a_hard_link_to_a_kept_file_is_refused() {
    let home = TemporaryHome::new();
    let kept = home.create_file("documents/thesis.txt");
    home.create_folder("projects/app");
    let other_name = home.path("projects/app/output.txt");
    fs::hard_link(&kept, &other_name).unwrap();
    let gate = home.build_gate(GateOptions {
        keep: vec![kept],
        ..GateOptions::default()
    });
    assert!(matches!(
        gate.check(&home.describe(&other_name)),
        Err(Refusal::Kept { .. })
    ));
}

#[test]
fn a_chain_of_links_cannot_lead_out_of_the_root() {
    let home = TemporaryHome::new();
    home.create_folder("documents/letters");
    let root = home.create_folder("projects/app");
    link_to_folder(&home.path("documents"), &home.path("projects/hop"));
    link_to_folder(&home.path("projects/hop"), &root.join("node_modules"));
    let item = describe_folder(&root.join("node_modules/letters"), &root);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::OutsideRoot { .. })
    ));
}

#[test]
fn a_root_that_is_protected_opens_nothing() {
    let home = TemporaryHome::new();
    let folder = home.create_folder(".ssh/old/keys");
    let item = describe_folder(&folder, &home.path(".ssh"));
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn letter_case_cannot_hide_a_protected_folder() {
    let home = TemporaryHome::new();
    home.create_folder("own/config/deepwash/rules");
    let other_case = home.path("OWN/Config/DEEPWASH/rules");
    if !other_case.exists() {
        return;
    }
    assert!(matches!(
        home.open_gate().check(&home.describe(&other_case)),
        Err(Refusal::Protected { .. })
    ));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/closed");
    let item = home.describe(&folder);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
    let can_read_anything = fs::read_dir(&folder).is_ok();
    let outcome = home.open_gate().check(&item);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    if !can_read_anything {
        assert!(matches!(outcome, Err(Refusal::Unreadable { .. })));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_unicode_is_told_apart_from_its_lookalike() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let home = TemporaryHome::new();
    let projects = home.create_folder("projects");
    let kept = projects.join(OsStr::from_bytes(b"\xff"));
    let other = projects.join(OsStr::from_bytes(b"\xfe"));
    fs::create_dir(&kept).unwrap();
    fs::create_dir(&other).unwrap();
    let gate = home.build_gate(GateOptions {
        keep: vec![kept.clone()],
        ..GateOptions::default()
    });
    assert!(gate.check(&home.describe(&kept)).is_err());
    assert!(gate.check(&home.describe(&other)).is_ok());
}

#[test]
fn a_home_reached_through_a_link_is_still_the_home() {
    let mut home = TemporaryHome::new();
    let real_home = home.dirs.home.clone();
    let link = home.outer_folder().join("link-to-home");
    link_to_folder(&real_home, &link);
    home.dirs.home = link;
    let gate = home.open_gate();
    fs::create_dir_all(real_home.join("projects/app")).unwrap();
    let check = |path: &Path| gate.check(&describe_folder(path, &real_home));
    assert!(check(&real_home.join("projects/app")).is_ok());
    assert!(matches!(
        check(&real_home.join("projects")),
        Err(Refusal::Protected { .. })
    ));
}

#[cfg(unix)]
#[test]
fn an_entry_that_is_neither_a_file_a_folder_nor_a_link_is_refused() {
    use std::os::unix::net::UnixListener;

    let home = TemporaryHome::new();
    let socket = home.create_folder("a/b").join("socket");
    let _listener = UnixListener::bind(&socket).unwrap();
    assert!(matches!(
        home.open_gate().check(&home.describe(&socket)),
        Err(Refusal::UnknownKind { .. })
    ));
}

#[test]
fn a_path_that_leads_elsewhere_by_its_spelling_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    let check_spelled = |spelling: PathBuf| {
        let mut item = home.describe(&folder);
        if let Target::Path { path, .. } = &mut item.target {
            *path = spelling;
        }
        gate.check(&item)
    };
    assert!(matches!(
        check_spelled(home.path("projects/app/deep/../target")),
        Err(Refusal::Traversal { .. })
    ));
    assert!(matches!(
        check_spelled("projects/app/target".into()),
        Err(Refusal::NotAbsolute { .. })
    ));
}

#[cfg(unix)]
#[test]
fn a_link_cannot_hide_a_control_character_in_the_real_path() {
    let home = TemporaryHome::new();
    home.create_folder("projects/a\u{1b}b/target");
    let link = home.path("projects/link");
    link_to_folder(&home.path("projects/a\u{1b}b"), &link);
    assert!(matches!(
        home.open_gate().check(&home.describe(&link.join("target"))),
        Err(Refusal::ControlCharacter { .. })
    ));
}

#[test]
fn a_hard_link_to_a_protected_file_is_refused() {
    let home = TemporaryHome::new();
    let protected = home.create_file(".docker/config.json");
    home.create_folder("projects/app");
    let other_name = home.path("projects/app/output.json");
    fs::hard_link(&protected, &other_name).unwrap();
    assert!(matches!(
        home.open_gate().check(&home.describe(&other_name)),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn a_link_spelled_in_another_letter_case_is_refused() {
    let home = TemporaryHome::new();
    let target = home.create_folder("projects/real");
    link_to_folder(&target, &home.path("projects/link"));
    let other_case = home.path("projects/LINK");
    if fs::symlink_metadata(&other_case).is_err() {
        return;
    }
    assert!(matches!(
        home.open_gate().check(&home.describe(&other_case)),
        Err(Refusal::UnlistedLink { .. })
    ));
}
