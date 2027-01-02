use std::fs;

use super::fixtures::Installed;
use crate::exec::{OwnFileKind, OwnRemovalError};
use crate::model::CancelToken;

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
        !seen.contains("config.toml") && !seen.contains("last_totals"),
        "{seen}"
    );
    assert!(!installed.has("own/state/deepwash/journal.jsonl"));
    let asked = fs::read_to_string(installed.root.join("sudo.log")).unwrap();
    assert!(asked.contains("/usr/bin/dpkg --remove deepwash"), "{asked}");
}

#[test]
fn a_program_that_stays_keeps_its_history() {
    for script in ["exit 1", "exit 0"] {
        let installed = Installed::with_apt(script);
        let steps = installed.remove(&installed.plan()).unwrap();
        assert!(installed.program.exists());
        let failed = steps.iter().find(|step| step.place == installed.program);
        assert!(failed.unwrap().problem.is_some(), "{steps:?}");
        for file in ["journal.jsonl", "journal.1.jsonl", "journal.4.jsonl"] {
            assert!(
                installed.has(&format!("own/state/deepwash/{file}")),
                "{file}"
            );
        }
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
