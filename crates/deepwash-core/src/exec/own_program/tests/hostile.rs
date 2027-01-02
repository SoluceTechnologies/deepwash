use std::fs;
use std::os::unix::fs::symlink;

use super::fixtures::Installed;
use crate::exec::{OwnFile, OwnProgram, OwnRemovalError};
use crate::platform::metadata;
use crate::safety::tests::fixtures::GateOptions;

#[test]
fn a_linked_folder_is_not_entered() {
    let installed = Installed::by_hand();
    let real = installed.home.create_folder("dotfiles/deepwash");
    let settings = installed.home.create_file("dotfiles/deepwash/config.toml");
    let folder = installed.home.path("own/config/deepwash");
    fs::remove_dir_all(&folder).unwrap();
    symlink(&real, &folder).unwrap();
    let plan = installed.plan();
    assert_eq!(plan.staying[0].path, folder);
    installed.remove(&plan).unwrap();
    assert!(settings.exists() && folder.is_symlink());
}

#[test]
fn a_linked_file_loses_its_link_and_nothing_else() {
    let installed = Installed::by_hand();
    let target = installed.home.create_file("dotfiles/deepwash.toml");
    let settings = installed.home.path("own/config/deepwash/config.toml");
    fs::remove_file(&settings).unwrap();
    symlink(&target, &settings).unwrap();
    installed.remove(&installed.plan()).unwrap();
    assert!(target.exists() && !settings.is_symlink());
}

#[test]
fn a_folder_with_the_name_of_a_file_stays_whole() {
    let installed = Installed::by_hand();
    let settings = installed.home.path("own/config/deepwash/config.toml");
    fs::remove_file(&settings).unwrap();
    let inside = installed
        .home
        .create_file("own/config/deepwash/config.toml/work");
    installed.remove(&installed.plan()).unwrap();
    assert!(inside.exists());
}

#[test]
fn a_file_replaced_by_a_folder_after_the_preview_stays() {
    let installed = Installed::by_hand();
    let plan = installed.plan();
    let journal = installed.home.path("own/state/deepwash/journal.jsonl");
    fs::remove_file(&journal).unwrap();
    let inside = installed
        .home
        .create_file("own/state/deepwash/journal.jsonl/work");
    let steps = installed.remove(&plan).unwrap();
    let step = steps.iter().find(|step| step.place == journal).unwrap();
    assert!(step.problem.is_some());
    assert!(inside.exists());
}

#[test]
fn another_file_in_the_place_of_the_program_stays() {
    let installed = Installed::by_hand();
    let plan = installed.plan();
    fs::rename(&installed.program, installed.home.path("moved")).unwrap();
    fs::write(&installed.program, "another program").unwrap();
    let refused = installed.remove(&plan).unwrap_err();
    assert!(matches!(refused, OwnRemovalError::Changed), "{refused}");
    assert!(installed.program.exists());
    assert!(installed.has("own/config/deepwash/config.toml"));
}

#[test]
fn the_keep_list_wins() {
    let mut installed = Installed::by_hand();
    installed.keep = vec![
        installed.home.path("own/config"),
        installed.home.path("programs"),
    ];
    let plan = installed.plan();
    assert!(
        matches!(plan.program, OwnProgram::ByHand { .. }),
        "{plan:?}"
    );
    assert!(plan.staying[0].reason.contains("keep list"), "{plan:?}");
    installed.remove(&plan).unwrap();
    assert!(installed.has("own/config/deepwash/config.toml"));
    assert!(installed.program.exists());
}

#[test]
fn a_protected_place_keeps_the_program() {
    let directly_in_the_home = Installed::at("deepwash");
    let in_a_protected_folder = Installed::at(".ssh/deepwash");
    for installed in [directly_in_the_home, in_a_protected_folder] {
        let program = installed.find_program();
        assert!(matches!(program, OwnProgram::ByHand { .. }), "{program:?}");
        installed.remove(&installed.plan()).unwrap();
        assert!(installed.program.exists());
    }
}

#[test]
fn the_protection_is_lifted_for_known_files_only() {
    let installed = Installed::by_hand();
    let gate = installed.home.open_gate();
    for place in [
        "own/config/deepwash/config.toml",
        "own/state/deepwash/journal.jsonl",
        "own/config/deepwash",
        "own/state/deepwash",
    ] {
        let item = installed.home.describe(&installed.home.path(place));
        assert!(gate.check(&item).is_err(), "{place}");
    }
    for file in installed.plan().files {
        assert!(gate.clear_own_file(&file).is_ok(), "{file:?}");
    }
}

#[test]
fn the_gate_refuses_a_folder_that_pretends_to_be_a_file() {
    let installed = Installed::by_hand();
    let gate = installed.home.open_gate();
    let folder = installed.home.create_folder("own/state/deepwash/folder");
    assert!(gate.clear_own_file(&OwnFile::pretend(&folder)).is_err());
    let identity = metadata(&folder).unwrap().identity;
    assert!(gate.clear_own_program(&folder, identity).is_err());
}

#[test]
fn a_mount_or_a_place_outside_the_sandbox_is_refused() {
    let installed = Installed::by_hand();
    let file = installed.home.path("own/state/deepwash/journal.jsonl");
    let folder = file.parent().unwrap();
    let pretended = OwnFile::pretend(&file);
    let mounted = installed.home.build_gate(GateOptions {
        mounted: vec![file.clone()],
        ..GateOptions::default()
    });
    assert!(mounted.clear_own_file(&pretended).is_err());
    let elsewhere = installed.home.create_folder("elsewhere");
    let sandboxed = installed.home.build_gate(GateOptions {
        sandbox: Some(elsewhere.as_os_str()),
        ..GateOptions::default()
    });
    assert!(sandboxed.clear_own_file(&pretended).is_err());
    assert!(sandboxed.check_own_folder(folder).is_err());
    assert!(installed.home.open_gate().check_own_folder(folder).is_ok());
}

#[test]
fn an_empty_folder_that_is_kept_stays() {
    let mut installed = Installed::by_hand();
    let folder = installed.home.path("own/cache/deepwash");
    fs::remove_file(folder.join("last_totals.json")).unwrap();
    installed.keep = vec![folder.clone()];
    installed.remove(&installed.plan()).unwrap();
    assert!(folder.is_dir());
}
