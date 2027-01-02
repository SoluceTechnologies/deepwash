use std::fs;
use std::os::unix::fs::symlink;
use std::time::{Duration, SystemTime};

use super::computer::{TestComputer, UPDATE};
use crate::exec::owner_fixtures::AGREEING_SUDO;
use crate::journal::Outcome;
use crate::model::{Size, Target};
use crate::safety::tests::fixtures::GateOptions;
use crate::safety::{Guard, Refusal};

const TASK: &str = "file-types";

#[test]
fn a_task_runs_its_command_and_frees_nothing() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let applied = computer.apply(&[]);
    assert_eq!(applied.outcomes[TASK], (Outcome::Removed, Size::Exact(0)));
    let folder = computer.find_types();
    assert_eq!(
        computer.system.read("updated.log"),
        format!("{}\n", folder.display())
    );
    assert!(folder.join("packages/acme.xml").exists());
}

#[test]
fn a_command_without_a_folder_runs_as_well() {
    let mut computer = TestComputer::new();
    computer.system.add_system_program("sudo", AGREEING_SUDO);
    computer
        .system
        .add_system_program("resolvectl", "echo \"$*\" > names.log");
    computer.scan();
    let applied = computer.apply(&["dns-cache"]);
    assert_eq!(
        *applied.outcome("dns-cache"),
        Outcome::Removed,
        "{:?}",
        applied.events
    );
    assert_eq!(computer.system.read("names.log"), "flush-caches\n");
}

#[test]
fn a_task_that_is_no_longer_needed_is_skipped_by_the_guard() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    fs::write(computer.find_types().join("version"), "2.4\n").unwrap();
    let applied = computer.apply(&[]);
    let reason = applied.explain_skip(TASK);
    assert!(reason.contains("not needed any more"), "{reason}");
    assert_eq!(computer.system.read("updated.log"), "");
}

#[test]
fn a_command_that_changed_since_is_skipped() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let item = computer.find(TASK).clone();
    computer.make_guard().still_ok(&item).unwrap();
    let mut other = item.clone();
    if let Target::Owner { command_line, .. } = &mut other.target {
        command_line[1] = "/etc".into();
    }
    assert!(computer.make_guard().still_ok(&other).is_err());
}

#[test]
fn a_failed_task_stops_no_other() {
    let mut computer = TestComputer::with_a_new_file_type();
    let broken = "echo broken >&2; exit 1";
    computer
        .system
        .add_user_program("update-mime-database", broken);
    computer
        .system
        .add_user_program("update-desktop-database", "echo \"$2\" > applications.log");
    let entry = "[Desktop Entry]\nType=Application\nMimeType=text/plain;\n";
    let applications = computer.workshop.home.path(".local/share/applications");
    fs::create_dir_all(&applications).unwrap();
    fs::write(applications.join("a.desktop"), entry).unwrap();
    computer.scan();
    let applied = computer.apply(&[]);
    assert!(applied.explain_failure(TASK).contains("broken"));
    assert_eq!(
        *applied.outcome("applications-for-file-types"),
        Outcome::Removed
    );
    let folder = format!("{}\n", applications.display());
    assert_eq!(computer.system.read("applications.log"), folder);
}

#[test]
fn a_kept_folder_keeps_its_task_away() {
    for kept in ["", "packages/acme.xml", ".."] {
        let mut computer = TestComputer::with_a_new_file_type();
        computer.scan();
        computer.workshop.keep = vec![match kept {
            ".." => computer.workshop.home.path(".local"),
            below => computer.find_types().join(below),
        }];
        let applied = computer.apply(&[]);
        let reason = applied.explain_skip(TASK);
        assert!(reason.contains("keep list"), "{reason}");
        assert_eq!(computer.system.read("updated.log"), "");
    }
}

#[test]
fn a_folder_behind_a_link_is_the_real_one_and_a_protected_one_is_refused() {
    let mut computer = TestComputer::with_a_new_file_type();
    let protected = computer.workshop.home.path(".ssh");
    fs::rename(computer.find_types(), &protected).unwrap();
    symlink(&protected, computer.find_types()).unwrap();
    computer.scan();
    assert_eq!(computer.find(TASK).find_path(), Some(protected.as_path()));
    let applied = computer.apply(&[]);
    let reason = applied.explain_skip(TASK);
    assert!(reason.contains("never removes"), "{reason}");
    assert_eq!(computer.system.read("updated.log"), "");
}

#[test]
fn a_folder_that_was_replaced_by_a_link_is_refused() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let elsewhere = computer.workshop.home.path("elsewhere");
    fs::rename(computer.find_types(), &elsewhere).unwrap();
    symlink(&elsewhere, computer.find_types()).unwrap();
    let applied = computer.apply(&[]);
    applied.explain_skip(TASK);
    assert_eq!(computer.system.read("updated.log"), "");
    computer
        .system
        .add_user_program("update-mime-database", UPDATE);
}

#[test]
fn a_file_in_the_place_of_the_folder_is_refused() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let item = computer.find(TASK).clone();
    fs::remove_dir_all(computer.find_types()).unwrap();
    fs::write(computer.find_types(), "a file").unwrap();
    let gate = (computer.workshop.home).build_gate(GateOptions::default());
    let refusal = gate.check_folders_of_a_command(&item);
    assert!(matches!(refusal, Err(Refusal::NotAFolder { .. })));
}

#[test]
fn a_need_that_became_unknown_stops_only_what_the_scan_ticked() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let types = fs::File::open(computer.find_types().join("packages/acme.xml")).unwrap();
    let tomorrow = SystemTime::now() + Duration::from_secs(86_400);
    types.set_modified(tomorrow).unwrap();
    let mut item = computer.find(TASK).clone();
    let refusal = computer.make_guard().still_ok(&item).unwrap_err();
    assert!(refusal.contains("not known any more"), "{refusal}");
    item.preselected = false;
    computer.make_guard().still_ok(&item).unwrap();
}

#[test]
fn a_command_of_a_cache_never_passes_as_a_task() {
    use crate::model::{Item, OwnerCommand, Tool};

    let mut computer = TestComputer::with_a_new_file_type();
    computer.scan();
    let item = computer.find(TASK).clone();
    let gate = computer.workshop.home.build_gate(GateOptions::default());
    gate.check_folders_of_a_command(&item).unwrap();
    let Target::Owner { command, place, .. } = &item.target else {
        panic!("{item:?}");
    };
    let (command, place) = (*command, place.clone());
    let with = |command: OwnerCommand, place, tool| {
        let mut other = item.clone();
        if let Target::Owner {
            command: known,
            place: folder,
            ..
        } = &mut other.target
        {
            (*known, *folder) = (command, place);
        }
        Item { tool, ..other }
    };
    for (other, tool) in [
        (OwnerCommand::UvCacheClean, Tool::Optimize),
        (command, Tool::Clean),
    ] {
        let refusal = gate.check_folders_of_a_command(&with(other, place.clone(), tool));
        assert!(matches!(refusal, Err(Refusal::WrongTarget { .. })));
    }
    let without_a_folder = with(command, None, Tool::Optimize);
    let refusal = gate.check_folders_of_a_command(&without_a_folder);
    assert!(matches!(refusal, Err(Refusal::NoFolder { .. })));
}
