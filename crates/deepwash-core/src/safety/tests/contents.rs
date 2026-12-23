use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::fixtures::{GateOptions, TemporaryHome, with_method};
use crate::model::{FileIdentity, Method, Size, Target};
use crate::platform::{DirEntryMeta, Kind, Meta, metadata};
use crate::safety::contents::Inspection;
use crate::safety::{Cleared, Gate, Refusal};
use crate::scan::{Measured, Sight, Walker};

const OWN_VOLUME: u64 = 7;

fn inspect(gate: &Gate, cleared: &Cleared) -> Result<Measured, Refusal> {
    let walker = Walker::new(Some(4), gate.load_mounts().unwrap()).unwrap();
    gate.check_contents(cleared, &walker)
}

fn check_and_inspect(home: &TemporaryHome, folder: &Path) -> Result<Measured, Refusal> {
    let gate = home.open_gate();
    let cleared = gate.check(&home.describe(folder)).unwrap();
    inspect(&gate, &cleared)
}

#[test]
fn an_ordinary_folder_gives_its_fresh_size() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    let cleared = gate.check(&home.describe(&folder)).unwrap();
    let file = home.create_file("projects/app/target/debug/app.o");
    let measured = inspect(&gate, &cleared).unwrap();
    let expected: u64 = [folder.as_path(), file.parent().unwrap(), &file]
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .iter()
        .sum();
    assert!([Size::Exact(expected), Size::Estimated(expected)].contains(&measured.size));
    assert_eq!(measured.entries, 2);
}

#[test]
fn a_file_is_measured_without_a_walk() {
    let home = TemporaryHome::new();
    let file = home.create_file("downloads/setup.pkg");
    let measured = check_and_inspect(&home, &file).unwrap();
    assert_eq!(measured.entries, 0);
    assert!(matches!(measured.size, Size::Exact(_)));
}

#[test]
fn a_protected_name_at_any_depth_refuses_the_item() {
    for name in [".ssh/id", ".gnupg/ring", ".aws/key", "a.kdbx", "B.KDBX"] {
        let home = TemporaryHome::new();
        home.create_file(&format!("projects/app/target/one/two/three/{name}"));
        let refusal = check_and_inspect(&home, &home.path("projects/app/target")).unwrap_err();
        assert!(matches!(refusal, Refusal::Protected { .. }), "{refusal}");
        let message = refusal.to_string();
        assert!(message.contains("contains"), "{message}");
        assert!(
            message.contains(name.split('/').next().unwrap()),
            "{message}"
        );
    }
}

#[test]
fn a_mount_that_the_first_check_did_not_see_refuses_the_item() {
    let home = TemporaryHome::new();
    let file = home.create_file("projects/app/target/disk/file");
    let mounted = file.parent().unwrap().to_path_buf();
    let folder = home.path("projects/app/target");
    let cleared = home.open_gate().check(&home.describe(&folder)).unwrap();
    let later_gate = home.build_gate(GateOptions {
        mounted: vec![mounted.clone()],
        ..GateOptions::default()
    });
    let refusal = inspect(&later_gate, &cleared).unwrap_err();
    assert!(
        matches!(&refusal, Refusal::MountInside { mount, .. } if mount.ends_with("target/disk")),
        "{refusal}"
    );
}

#[test]
fn an_item_replaced_after_the_first_check_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    let cleared = gate.check(&home.describe(&folder)).unwrap();
    fs::rename(&folder, home.path("projects/app/old")).unwrap();
    assert!(matches!(
        inspect(&gate, &cleared),
        Err(Refusal::Gone { .. })
    ));
    fs::rename(home.create_folder("projects/app/new"), &folder).unwrap();
    assert!(matches!(
        inspect(&gate, &cleared),
        Err(Refusal::Replaced { .. })
    ));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_refuses_the_item() {
    use std::os::unix::fs::PermissionsExt;

    if rustix::process::geteuid().is_root() {
        return;
    }
    let home = TemporaryHome::new();
    let locked = home.create_folder("projects/app/target/deep/locked");
    let set_mode = |mode| fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o000);
    let outcome = check_and_inspect(&home, &home.path("projects/app/target"));
    set_mode(0o755);
    let refusal = outcome.unwrap_err();
    assert!(
        matches!(&refusal, Refusal::Unreadable { path, .. } if *path == locked),
        "{refusal}"
    );
}

#[cfg(unix)]
#[test]
fn a_folder_that_only_gives_its_names_refuses_the_item() {
    use std::os::unix::fs::PermissionsExt;

    if rustix::process::geteuid().is_root() {
        return;
    }
    let home = TemporaryHome::new();
    let locked = home.create_folder("projects/app/target/deep/locked");
    home.create_file("projects/app/target/deep/locked/file");
    let set_mode = |mode| fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o444);
    let outcome = check_and_inspect(&home, &home.path("projects/app/target"));
    set_mode(0o755);
    let refusal = outcome.unwrap_err();
    assert!(
        matches!(&refusal, Refusal::Unreadable { path, .. } if *path == locked),
        "{refusal}"
    );
}

#[cfg(unix)]
#[test]
fn a_link_is_neither_followed_nor_refused() {
    let home = TemporaryHome::new();
    home.create_file("work/.ssh/id");
    let folder = home.create_folder("projects/app/target");
    std::os::unix::fs::symlink(home.path("work"), folder.join("link")).unwrap();
    assert_eq!(check_and_inspect(&home, &folder).unwrap().entries, 1);
}

#[test]
fn emptying_a_folder_goes_through_the_same_inspection() {
    let home = TemporaryHome::new();
    home.create_file("projects/app/target/one/.ssh/id");
    let folder = home.path("projects/app/target");
    let gate = home.open_gate();
    let item = with_method(home.describe(&folder), Method::EmptyContents);
    let cleared = gate.check(&item).unwrap();
    assert!(matches!(
        inspect(&gate, &cleared),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn a_container_object_has_no_contents_to_inspect() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    let image = super::fixtures::describe_engine_object(crate::model::DockerKind::Image);
    let cleared = gate
        .check_engine(&image, &crate::safety::LiveState::NotApplicable)
        .unwrap();
    assert!(matches!(cleared.target(), Target::Docker { .. }));
    assert!(matches!(
        inspect(&gate, &cleared),
        Err(Refusal::WrongTarget { .. })
    ));
}

fn list_entry(kind: Kind, volume: u64, owner_is_me: Option<bool>) -> DirEntryMeta {
    DirEntryMeta {
        name: "entry".into(),
        meta: Meta {
            identity: FileIdentity {
                volume,
                file: 1,
                created: None,
            },
            kind,
            allocated: Some(0),
            len: 0,
            links: Some(1),
            modified: UNIX_EPOCH,
            owner_is_me,
        },
    }
}

fn find_problem(kind: Kind, volume: u64) -> Option<Refusal> {
    find_problem_of(&list_entry(kind, volume, Some(true)))
}

fn find_problem_of(entry: &DirEntryMeta) -> Option<Refusal> {
    let item = PathBuf::from("/work/app/target");
    let inspection = Inspection::new(&item, OWN_VOLUME, &|_| false);
    inspection.look(&item.join("deep"), Sight::Entry(entry));
    inspection.conclude()
}

#[test]
fn a_folder_on_another_device_or_subvolume_refuses_the_item() {
    let refusal = find_problem(Kind::Dir, OWN_VOLUME + 1).unwrap();
    assert!(
        matches!(&refusal, Refusal::OtherFilesystemInside { folder, .. } if folder.ends_with("deep/entry")),
        "{refusal}"
    );
    assert!(find_problem(Kind::Dir, OWN_VOLUME).is_none());
}

#[test]
fn a_folder_of_another_user_refuses_the_item_and_a_file_does_not() {
    let find = |kind, owner_is_me| find_problem_of(&list_entry(kind, OWN_VOLUME, owner_is_me));
    let refusal = find(Kind::Dir, Some(false)).unwrap();
    assert!(
        matches!(&refusal, Refusal::NotOwner { path } if path.ends_with("deep/entry")),
        "{refusal}"
    );
    assert!(find(Kind::Dir, None).is_none());
    assert!(find(Kind::File, Some(false)).is_none());
}

#[test]
fn a_file_of_a_layered_filesystem_may_name_another_device() {
    assert!(find_problem(Kind::File, OWN_VOLUME + 1).is_none());
}

#[test]
fn a_special_folder_of_windows_is_refused_and_a_socket_is_not() {
    let is_refused = find_problem(Kind::Other, OWN_VOLUME).is_some();
    assert_eq!(is_refused, cfg!(windows));
}

#[cfg(windows)]
#[test]
fn contents_of_a_folder_whose_name_ends_with_a_dot_are_inspected() {
    let home = TemporaryHome::new();
    home.create_file("projects/app/target/name/harmless");
    let folder = home.path("projects/app/target");
    let literal = fs::canonicalize(&folder).unwrap();
    fs::create_dir(literal.join("name.")).unwrap();
    fs::create_dir(literal.join("name.").join(".ssh")).unwrap();
    assert!(matches!(
        check_and_inspect(&home, &folder),
        Err(Refusal::Protected { .. })
    ));
    fs::remove_dir(literal.join("name.").join(".ssh")).unwrap();
    fs::remove_dir(literal.join("name.")).unwrap();
}
