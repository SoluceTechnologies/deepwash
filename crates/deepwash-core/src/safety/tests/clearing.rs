use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use super::fixtures::{
    GateOptions, TemporaryHome, describe_engine_object, describe_folder, read_cleared_path,
    with_method,
};
use crate::model::{DockerKind, FileIdentity, Item, Method, State, Target};
use crate::safety::link_names::LinkNames;
use crate::safety::location::locate;
use crate::safety::system::System;
use crate::safety::{Cleared, Refusal};

const LONGER_THAN_A_COARSE_CLOCK_TICK: Duration = Duration::from_millis(20);

trait NeverCloned<Marker> {
    fn confirm() {}
}

impl<Any> NeverCloned<()> for Any {}

impl<Cloneable: Clone> NeverCloned<u8> for Cloneable {}

fn with_identity(item: &Item, change: impl Fn(&mut FileIdentity)) -> Item {
    let mut changed = item.clone();
    if let Target::Path { identity, .. } = &mut changed.target {
        change(identity);
    }
    changed
}

#[test]
fn a_clearance_cannot_be_copied() {
    <Cleared as NeverCloned<_>>::confirm();
}

#[test]
fn build_output_is_cleared_with_everything_its_removal_needs() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    for method in [Method::Delete, Method::EmptyContents, Method::Trash] {
        let item = with_method(home.describe(&folder), method);
        assert_eq!(gate.check(&item).unwrap().target(), &item.target);
    }
}

#[test]
fn a_file_is_cleared() {
    let home = TemporaryHome::new();
    let file = home.create_file("downloads/setup.pkg");
    let item = home.describe(&file);
    assert_eq!(read_cleared_path(&home.open_gate(), &item), file);
}

#[test]
fn an_item_that_is_not_available_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    for state in [
        State::Protected("in use".into()),
        State::Skipped("too recent".into()),
    ] {
        let item = Item {
            state,
            ..home.describe(&folder)
        };
        let refusal = home.open_gate().check(&item).unwrap_err();
        assert!(matches!(refusal, Refusal::NotAvailable { .. }));
    }
}

#[test]
fn a_container_is_not_checked_as_a_path() {
    let home = TemporaryHome::new();
    let item = describe_engine_object(DockerKind::Image);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::WrongTarget { .. })
    ));
}

#[test]
fn a_folder_that_vanished_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let mut item = home.describe(&folder);
    if let Target::Path { path, .. } = &mut item.target {
        *path = home.path("projects/app/missing");
    }
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Gone { .. })
    ));
    if let Target::Path { path, .. } = &mut item.target {
        *path = home.path("projects/missing/target");
    }
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::UnresolvedParent { .. })
    ));
}

#[test]
fn replaced_folder_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let item = home.describe(&folder);
    fs::rename(&folder, home.path("projects/app/old")).unwrap();
    thread::sleep(LONGER_THAN_A_COARSE_CLOCK_TICK);
    fs::create_dir(&folder).unwrap();
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Replaced { .. })
    ));
}

#[test]
fn identity_information_missing_on_one_side_is_a_mismatch() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    let item = home.describe(&folder);
    let other_creation = with_identity(&item, |identity| {
        identity.created = match identity.created {
            Some(_) => None,
            None => Some(std::time::SystemTime::now()),
        };
    });
    let other_volume = with_identity(&item, |identity| identity.volume ^= 1);
    let other_file = with_identity(&item, |identity| identity.file ^= 1);
    assert!(gate.check(&item).is_ok());
    for changed in [other_creation, other_volume, other_file] {
        assert!(matches!(
            gate.check(&changed),
            Err(Refusal::Replaced { .. })
        ));
    }
}

#[test]
fn outside_declared_root_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    home.create_folder("projects/app-other");
    let gate = home.open_gate();
    for root in [
        "projects/app-other",
        "projects/app/target",
        "projects/ap",
        "other",
    ] {
        let root = home.create_folder(root);
        assert!(
            matches!(
                gate.check(&describe_folder(&folder, &root)),
                Err(Refusal::OutsideRoot { .. })
            ),
            "{}",
            root.display()
        );
    }
    let missing_root = home.path("nowhere");
    assert!(matches!(
        gate.check(&describe_folder(&folder, &missing_root)),
        Err(Refusal::UnresolvedRoot { .. })
    ));
    for root in ["", "."] {
        assert!(matches!(
            gate.check(&describe_folder(&folder, Path::new(root))),
            Err(Refusal::NotAbsolute { .. })
        ));
    }
}

#[test]
fn a_mount_at_below_or_around_the_item_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let root = home.create_folder("projects");
    let item = describe_folder(&folder, &root);
    for mounted in [
        "projects/app/target",
        "projects/app/target/deep/mount",
        "projects/app",
    ] {
        let gate = home.build_gate(GateOptions {
            mounted: vec![home.path(mounted)],
            ..GateOptions::default()
        });
        assert!(
            matches!(gate.check(&item), Err(Refusal::MountInside { .. })),
            "{mounted}"
        );
    }
    for mounted in ["projects", "projects/app/target-other"] {
        let gate = home.build_gate(GateOptions {
            mounted: vec![home.path(mounted)],
            ..GateOptions::default()
        });
        assert!(gate.check(&item).is_ok(), "{mounted}");
    }
}

#[test]
fn only_an_owner_known_to_be_me_is_accepted() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home.open_gate();
    let item = home.describe(&folder);
    let check_owned = |owner_is_me| {
        let mut location = locate(&folder, &LinkNames::new(System::CURRENT)).unwrap();
        location.meta.owner_is_me = owner_is_me;
        gate.check_location(&item, location)
    };
    assert!(check_owned(Some(true)).is_ok());
    assert!(matches!(
        check_owned(Some(false)),
        Err(Refusal::NotOwner { .. })
    ));
    assert!(matches!(
        check_owned(None),
        Err(Refusal::UndeterminedOwner { .. })
    ));
}

#[test]
fn emptying_something_else_than_a_folder_is_refused() {
    let home = TemporaryHome::new();
    let file = home.create_file("downloads/setup.pkg");
    let item = with_method(home.describe(&file), Method::EmptyContents);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::NotAFolder { .. })
    ));
}
