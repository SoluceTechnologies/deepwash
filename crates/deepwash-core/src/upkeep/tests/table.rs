use std::collections::HashSet;

use super::computer::TestComputer;
use crate::exec::find_owner_row;
use crate::model::{OwnerCommand, Tool};
use crate::safety::System;
use crate::upkeep::table::list_rows;
use crate::upkeep::{Need, UpkeepAction, UpkeepTask};

const WORDS_THAT_CHANGE_SOMETHING: [&str; 16] = [
    "chown", "clean", "clear", "delete", "disable", "erase", "flush", "install", "kill", "purge",
    "remove", "repair", "reset", "rm", "scannow", "sudo",
];

fn list_tasks() -> impl Iterator<Item = &'static UpkeepTask> {
    let systems = [System::Linux, System::MacOs, System::Windows];
    systems.into_iter().flat_map(|system| {
        let rows = list_rows(system).iter();
        rows.map(move |row| {
            assert_eq!(row.task.system, system, "{}", row.task.id);
            &row.task
        })
    })
}

fn read_changes(task: &UpkeepTask) -> Option<&'static str> {
    match task.action {
        UpkeepAction::Command { changes, .. } => Some(changes),
        UpkeepAction::Report { .. } => None,
    }
}

#[test]
fn every_task_names_its_source_and_what_it_changes() {
    for task in list_tasks() {
        let id = task.id;
        assert!(task.source.starts_with("https://"), "{id}");
        assert!(!task.source.contains(' '), "{id}");
        for text in [task.name, read_changes(task).unwrap_or(task.why), task.why] {
            assert!(text.len() > 10 && !text.ends_with('.'), "{id}: {text}");
        }
        let is_plain = |letter: char| letter.is_ascii_lowercase() || letter == '-';
        assert!(!id.is_empty() && id.chars().all(is_plain), "{id}");
    }
}

#[test]
fn every_task_of_a_system_has_its_own_name() {
    let mut known = HashSet::new();
    for task in list_tasks() {
        assert!(
            known.insert(format!("{:?} {}", task.system, task.id)),
            "{}",
            task.id
        );
    }
}

#[test]
fn a_report_offers_no_action() {
    for task in list_tasks() {
        let UpkeepAction::Report { shows_more } = task.action else {
            continue;
        };
        assert!(!shows_more.is_empty(), "{}", task.id);
        let mut words = shows_more.split(|letter: char| !letter.is_ascii_alphanumeric());
        let found = words.find(|word| WORDS_THAT_CHANGE_SOMETHING.contains(word));
        assert_eq!(found, None, "{}", task.id);
    }
}

#[test]
fn every_command_of_a_task_is_a_row_of_its_system_that_frees_nothing() {
    let mut named = HashSet::new();
    for task in list_tasks() {
        let UpkeepAction::Command { command, .. } = task.action else {
            continue;
        };
        let row = find_owner_row(command, task.system).unwrap();
        assert!(!row.empties.frees_space(), "{}", task.id);
        assert!(row.sources.contains(&task.source), "{}", task.id);
        assert_eq!(command.belongs_to(), Tool::Optimize);
        named.insert(command);
    }
    let of_upkeep = OwnerCommand::ALL.into_iter();
    let of_upkeep = of_upkeep.filter(|command| command.belongs_to() == Tool::Optimize);
    assert_eq!(of_upkeep.collect::<HashSet<_>>(), named);
}

#[test]
fn what_runs_for_hours_on_windows_is_only_a_report() {
    let mut rows = list_rows(System::Windows).iter();
    let drives = rows.find(|row| row.task.id == "drive-optimization");
    let action = drives.unwrap().task.action;
    assert!(
        matches!(action, UpkeepAction::Report { shows_more } if shows_more == "dfrgui"),
        "{action:?}"
    );
}

#[test]
fn a_person_who_knows_no_computer_words_reads_the_names() {
    for task in list_tasks() {
        let text = format!("{} {}", task.name, task.why).to_lowercase();
        for word in [
            "systemd", "mime", "dns", "cache", "trim", "launchd", "daemon", "unit",
        ] {
            assert!(!text.contains(word), "{}: {word}", task.id);
        }
    }
}

#[test]
fn only_the_cache_of_names_is_offered_without_a_check() {
    let computer = TestComputer::new();
    computer.make_folder("run/systemd/resolve");
    for system in [System::Linux, System::MacOs, System::Windows] {
        let findings = computer.check_all(list_rows(system)).into_iter();
        let on_request = findings.filter(|finding| finding.need == Need::OnRequest);
        let names: Vec<&str> = on_request.map(|finding| finding.task.id).collect();
        assert_eq!(names, ["dns-cache"], "{system:?}");
    }
}

#[test]
fn every_name_fits_in_the_narrowest_window() {
    for task in list_tasks() {
        let most = match task.action {
            UpkeepAction::Command { .. } => 38,
            UpkeepAction::Report { .. } => 40,
        };
        assert!(task.name.len() <= most, "{}", task.name);
    }
}

#[test]
fn no_task_promises_speed() {
    for task in list_tasks() {
        let changes = read_changes(task).unwrap_or_default();
        let text = format!("{} {changes} {}", task.name, task.why).to_lowercase();
        for word in ["faster", "speed", "slow", "boost", "performance"] {
            assert!(!text.contains(word), "{}: {word}", task.id);
        }
    }
}
