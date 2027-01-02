#[cfg(target_os = "linux")]
use std::path::Path;

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder};
use super::owner::Command;
#[cfg(target_os = "linux")]
use crate::exec::opens_system_folder;
#[cfg(target_os = "linux")]
use crate::model::OwnerCommand;
use crate::safety::Refusal;

#[test]
fn a_folder_that_a_command_may_also_change_is_followed_to_its_end() {
    let command = Command::new();
    let kept = command.home.create_folder(".data/precious");
    std::fs::create_dir_all(command.also.parent().unwrap()).unwrap();
    link_to_folder(&kept, &command.also);
    for folder in [&kept, &command.also] {
        let refusal = command.check_keeping(folder).unwrap_err();
        assert!(matches!(refusal, Refusal::Kept { .. }), "{refusal}");
    }
    command.check_keeping(&command.home.path("other")).unwrap();
}

#[test]
fn a_place_that_became_a_link_is_refused() {
    let command = Command::new();
    std::fs::remove_dir(&command.place).unwrap();
    link_to_folder(&command.home.create_folder("other"), &command.place);
    let gate = command.open_gate(GateOptions::default());
    let refusal = gate.check_owner(&command.describe()).unwrap_err();
    assert!(matches!(refusal, Refusal::Replaced { .. }), "{refusal}");
}

#[test]
fn a_command_never_changes_a_protected_folder() {
    for protected in ["Documents", ".ssh", ".gnupg/private-keys-v1.d", ""] {
        let mut command = Command::new();
        let real = command.home.create_folder(protected);
        let real = crate::platform::resolve_path(&real).unwrap();
        std::fs::create_dir_all(command.also.parent().unwrap()).unwrap();
        link_to_folder(&real, &command.also);
        let gate = command.open_gate(GateOptions::default());
        let refusal = gate.check_owner(&command.describe()).unwrap_err();
        assert!(
            matches!(refusal, Refusal::Protected { .. }),
            "{protected}: {refusal}"
        );
        command.also = command.home.path(".local/missing");
        command.place = real;
        let refusal = gate.check_owner(&command.describe()).unwrap_err();
        assert!(
            matches!(refusal, Refusal::Protected { .. }),
            "{protected}: {refusal}"
        );
    }
}

#[test]
fn a_mount_at_or_inside_a_folder_of_the_person_stops_its_command() {
    let command = Command::new();
    std::fs::create_dir_all(&command.also).unwrap();
    for folder in [&command.place, &command.also] {
        for mounted in [folder.clone(), folder.join("archive")] {
            let gate = command.open_gate(GateOptions {
                mounted: vec![mounted.clone()],
                ..GateOptions::default()
            });
            let refusal = gate.check_owner(&command.describe()).unwrap_err();
            assert!(
                matches!(refusal, Refusal::MountInside { .. }),
                "{mounted:?}: {refusal}"
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_system_folder_is_open_to_its_own_command_only_and_never_through_a_link() {
    let command = Command::new();
    let gate = command.open_gate(GateOptions::default());
    let folder = Path::new("/usr/share");
    gate.check_real_folder(folder, true).unwrap();
    let refusal = gate.check_real_folder(folder, false).unwrap_err();
    assert!(matches!(refusal, Refusal::Protected { .. }), "{refusal}");
    let refusal = command
        .open_gate(GateOptions {
            mounted: vec!["/usr/share/inside".into()],
            ..GateOptions::default()
        })
        .check_real_folder(folder, true)
        .unwrap_err();
    assert!(matches!(refusal, Refusal::MountInside { .. }), "{refusal}");
    let linked = Command {
        also: command.home.path("linked"),
        ..Command::new()
    };
    link_to_folder(folder, &linked.also);
    let refusal = gate.check_owner(&linked.describe()).unwrap_err();
    assert!(matches!(refusal, Refusal::Protected { .. }), "{refusal}");
}

#[test]
fn a_protected_name_stays_closed_to_the_command_that_opens_its_folder() {
    let home = TemporaryHome::new();
    let gate = home.build_gate(GateOptions::default());
    gate.check_real_folder(&home.create_file("system/cache.index"), true)
        .unwrap();
    for name in [".ssh", "passwords.kdbx"] {
        let path = home.create_file(&format!("system/{name}"));
        let refusal = gate.check_real_folder(&path, true).unwrap_err();
        assert!(matches!(refusal, Refusal::Protected { .. }), "{refusal}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_command_opens_the_folders_of_its_row_and_nothing_around_them() {
    let snap = ["vlc", "200"].map(str::to_string);
    for (command, values, folder, is_open) in [
        (
            OwnerCommand::AptClean,
            &[][..],
            "/var/cache/apt/archives",
            true,
        ),
        (OwnerCommand::AptClean, &[], "/var/cache/apt", false),
        (
            OwnerCommand::AptClean,
            &[],
            "/var/cache/apt/archives/partial",
            false,
        ),
        (OwnerCommand::AptClean, &[], "/var/cache/libdnf5", false),
        (
            OwnerCommand::UvCacheClean,
            &[],
            "/var/cache/apt/archives",
            false,
        ),
        (
            OwnerCommand::SnapOldRevisions,
            &snap,
            "/var/snap/vlc/200",
            true,
        ),
        (
            OwnerCommand::SnapOldRevisions,
            &snap,
            "/var/snap/vlc/210",
            false,
        ),
        (
            OwnerCommand::SnapOldRevisions,
            &[],
            "/var/snap/{0}/{1}",
            false,
        ),
    ] {
        let opened = opens_system_folder(command, values, Path::new(folder));
        assert_eq!(opened, is_open, "{command:?} {folder}");
    }
}
