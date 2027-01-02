use std::fs;
use std::fs::Permissions;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::Installed;
use crate::exec::{OwnFile, OwnFileKind, OwnRemovalError, Program};
use crate::model::CancelToken;
use crate::safety::System;

const LONGEST_START: Duration = Duration::from_secs(30);
const REMOVES_THE_PROGRAM: &str = "find ../home/own -type f | sort > seen.log
/bin/rm ../home/programs/deepwash";

fn with_usual_folders(script: &str) -> String {
    format!("PATH=/usr/bin:/bin\n{script}")
}

#[test]
fn only_the_folders_of_deepwash_go() {
    let installed = Installed::by_hand();
    let neighbour = installed.home.create_file("own/config/other/settings");
    let beside = installed.home.create_file("programs/other");
    let steps = installed.remove(&installed.plan()).unwrap();
    assert!(steps.iter().all(|step| step.problem.is_none()), "{steps:?}");
    assert!(!installed.program.exists());
    assert!(neighbour.exists() && beside.exists());
    assert_eq!(
        installed.list_own(),
        [
            "cache",
            "config",
            "config/other",
            "config/other/settings",
            "state"
        ]
    );
}

#[test]
fn a_file_of_somebody_else_stays_and_its_folder_too() {
    let installed = Installed::by_hand();
    let foreign = [
        "own/config/deepwash/notes.txt",
        "own/config/deepwash/config.toml.bak",
        "own/config/deepwash/config.toml.1.x.tmp",
        "own/config/deepwash/journal.jsonl",
        "own/state/deepwash/journal.5.jsonl",
        "own/state/deepwash/journal.jsonl.old",
        "own/cache/deepwash/folder/last_totals.json",
    ];
    for file in foreign {
        installed.home.create_file(file);
    }
    let plan = installed.plan();
    let staying: Vec<_> = plan.staying.iter().map(|staying| &staying.path).collect();
    assert_eq!(staying.len(), foreign.len(), "{staying:?}");
    installed.remove(&plan).unwrap();
    for file in foreign {
        assert!(installed.has(file), "{file}");
    }
    assert!(!installed.has("own/config/deepwash/config.toml"));
    assert!(!installed.has("own/state/deepwash/journal.jsonl"));
    assert!(!installed.has("own/state/deepwash/run.lock"));
}

#[test]
fn the_journal_goes_last() {
    let installed = Installed::with_apt(&with_usual_folders(REMOVES_THE_PROGRAM));
    let steps = installed.remove(&installed.plan()).unwrap();
    assert!(steps.iter().all(|step| step.problem.is_none()), "{steps:?}");
    let seen = fs::read_to_string(installed.root.join("seen.log")).unwrap();
    assert!(seen.contains("journal.jsonl") && seen.contains("journal.4.jsonl"));
    assert!(
        seen.contains("config.toml") && !seen.contains("last_totals"),
        "{seen}"
    );
    assert!(!installed.has("own/state/deepwash/journal.jsonl"));
    let asked = fs::read_to_string(installed.root.join("sudo.log")).unwrap();
    assert!(asked.contains("/usr/bin/dpkg --remove deepwash"), "{asked}");
}

#[test]
fn a_program_that_stays_keeps_its_settings_and_its_history() {
    let mut on_windows = Installed::by_hand();
    on_windows.system = System::Windows;
    let mut in_another_package = Installed::with_apt("exit 0");
    let owner = format!("toolbox: {}\n", in_another_package.program.display());
    in_another_package.answer(Program::DpkgQuery, Ok(&owner));
    for (installed, fails) in [
        (Installed::with_apt("exit 1"), true),
        (Installed::with_apt("exit 0"), true),
        (on_windows, false),
        (in_another_package, false),
    ] {
        let plan = installed.plan();
        let mut going = plan.files.iter().map(OwnFile::kind);
        let goes = going.any(|kind| kind == OwnFileKind::Settings);
        assert_eq!(goes, fails, "the preview tells something else: {plan:?}");
        let steps = installed.remove(&plan).unwrap();
        assert!(installed.program.exists());
        let has_failed = steps.iter().any(|step| step.problem.is_some());
        assert_eq!(has_failed, fails, "{steps:?}");
        for file in [
            "config/deepwash/config.toml",
            "state/deepwash/journal.jsonl",
            "state/deepwash/journal.1.jsonl",
            "state/deepwash/journal.4.jsonl",
            "state/deepwash/run.lock",
        ] {
            assert!(installed.has(&format!("own/{file}")), "{file}: {steps:?}");
        }
        assert!(!installed.has("own/cache/deepwash"));
        assert!(!installed.has("own/state/deepwash/config.lock"));
    }
}

#[test]
fn without_the_right_nothing_goes() {
    let installed = Installed::with_apt("exit 0");
    installed.add_program("usr/bin/sudo", "echo 'a password is required' >&2; exit 1");
    let before = installed.list_own();
    let refused = installed.remove(&installed.plan()).unwrap_err();
    assert!(matches!(refused, OwnRemovalError::NoRights { .. }));
    assert!(
        refused.to_string().contains("dpkg --remove deepwash"),
        "{refused}"
    );
    let after = installed.list_own();
    assert_eq!(after, before);
}

#[test]
fn the_settings_stay_on_request() {
    let installed = Installed::by_hand();
    let plan = installed.plan_keeping(true).unwrap();
    assert!(
        plan.files
            .iter()
            .all(|file| file.kind() != OwnFileKind::Settings)
    );
    installed.remove(&plan).unwrap();
    assert_eq!(
        installed.list_own(),
        [
            "cache",
            "config",
            "config/deepwash",
            "config/deepwash/config.toml",
            "state"
        ]
    );
}

#[test]
fn a_cancelled_run_leaves_the_rest() {
    let installed = Installed::by_hand();
    let cancel = CancelToken::new();
    cancel.cancel();
    let before = installed.list_own();
    let steps = installed.remove_unless(&installed.plan(), &cancel).unwrap();
    assert!(steps.iter().all(|step| step.problem.is_some()), "{steps:?}");
    assert!(installed.program.exists());
    assert_eq!(installed.list_own().len(), before.len());
}

#[test]
fn a_cancel_after_the_program_is_gone_stops_nothing() {
    let waits = ": > started; while [ ! -e cancelled ]; do /bin/sleep 0.01; done; /bin/rm ../home/programs/deepwash";
    let installed = Installed::with_apt(waits);
    let (plan, cancel) = (installed.plan(), CancelToken::new());
    let (root, from_outside) = (installed.root.clone(), cancel.clone());
    let person = thread::spawn(move || {
        let beginning = Instant::now();
        while !root.join("started").exists() && beginning.elapsed() < LONGEST_START {
            thread::sleep(Duration::from_millis(5));
        }
        from_outside.cancel();
        fs::write(root.join("cancelled"), "").unwrap();
    });
    let steps = installed.remove_unless(&plan, &cancel).unwrap();
    person.join().unwrap();
    assert!(steps.iter().all(|step| step.problem.is_none()), "{steps:?}");
    assert_eq!(installed.list_own(), ["cache", "config", "state"]);
}

#[test]
fn another_deepwash_keeps_the_settings_it_needs() {
    let installed = Installed::by_hand();
    installed.add_program("user-bin/deepwash", "exit 0");
    let plan = installed.plan();
    assert_eq!(
        plan.other_programs,
        [installed.root.join("user-bin/deepwash")]
    );
    assert!(plan.leaves_a_program());
    installed.remove(&plan).unwrap();
    assert!(!installed.program.exists());
    assert!(installed.has("own/config/deepwash/config.toml"));
    assert!(installed.has("own/state/deepwash/journal.jsonl"));
}

#[test]
fn a_link_to_the_program_is_no_other_program_and_is_named() {
    let installed = Installed::by_hand();
    fs::set_permissions(&installed.program, Permissions::from_mode(0o755)).unwrap();
    let link = installed.root.join("user-bin/deepwash");
    symlink(&installed.program, &link).unwrap();
    let plan = installed.plan();
    assert!(!plan.leaves_a_program());
    let told = plan.staying.iter().find(|staying| staying.path == link);
    let reason = &told.unwrap().reason;
    assert!(reason.contains("leads nowhere afterwards"), "{reason}");
    let command = format!("run: rm {}", link.display());
    assert!(reason.contains(&command), "{reason}");
    installed.remove(&plan).unwrap();
    assert!(link.is_symlink() && !installed.program.exists());
}

#[test]
fn a_program_reached_through_a_linked_folder_is_no_link() {
    let installed = Installed::by_hand();
    fs::set_permissions(&installed.program, Permissions::from_mode(0o755)).unwrap();
    let folder = installed.program.parent().unwrap();
    installed.home.create_folder(".local");
    symlink(folder, installed.home.path(".local/bin")).unwrap();
    let plan = installed.plan();
    assert!(
        plan.staying.is_empty() && !plan.leaves_a_program(),
        "{plan:?}"
    );
}

#[test]
fn the_link_of_homebrew_is_left_to_homebrew() {
    let keg = "brew/Cellar/deepwash/2.0.0";
    let installed = Installed::at(&format!("{keg}/bin/deepwash"));
    installed
        .home
        .create_file(&format!("{keg}/INSTALL_RECEIPT.json"));
    fs::set_permissions(&installed.program, Permissions::from_mode(0o755)).unwrap();
    let link = installed.root.join("user-bin/deepwash");
    symlink(&installed.program, &link).unwrap();
    let plan = installed.plan();
    assert!(plan.staying.iter().all(|staying| staying.path != link));
}

#[test]
fn what_to_delete_later_is_a_folder_or_our_files_in_a_shared_one() {
    let mut installed = Installed::by_hand();
    installed.system = System::Windows;
    let folder = |name: &str| installed.home.path(&format!("own/{name}/deepwash"));
    assert_eq!(
        installed.plan().only_without_a_program,
        [folder("config"), folder("state")]
    );
    installed.home.create_file("own/config/deepwash/notes.txt");
    assert_eq!(
        installed.plan().only_without_a_program,
        [folder("config").join("config.toml"), folder("state")]
    );
    let kept = installed.plan_keeping(true).unwrap();
    assert_eq!(kept.only_without_a_program, [folder("state")]);
}

#[test]
fn a_deepwash_in_a_usual_place_counts_whatever_the_path_says() {
    for place in [
        "usr/bin",
        "usr/local/bin",
        "opt/homebrew/bin",
        "home/linuxbrew/.linuxbrew/bin",
    ] {
        let installed = Installed::by_hand();
        fs::create_dir_all(installed.root.join(place)).unwrap();
        installed.add_program(&format!("{place}/deepwash"), "exit 0");
        let other = installed.root.join(place).join("deepwash");
        assert_eq!(installed.plan().other_programs, [other], "{place}");
    }
    for place in [".cargo/bin/deepwash", ".local/bin/deepwash"] {
        let installed = Installed::by_hand();
        let other = installed.home.create_file(place);
        fs::set_permissions(&other, Permissions::from_mode(0o755)).unwrap();
        assert_eq!(installed.plan().other_programs, [other], "{place}");
    }
}

#[test]
fn a_link_of_a_tool_manager_is_shown_as_it_was_found() {
    let installed = Installed::by_hand();
    installed.add_program("usr/bin/mise", "exit 0");
    let link = installed.root.join("user-bin/deepwash");
    symlink(installed.root.join("usr/bin/mise"), &link).unwrap();
    assert_eq!(installed.plan().other_programs, [link]);
}
