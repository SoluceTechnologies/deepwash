use std::fs;

use super::fixtures::{MadeUpSystem, OLD_PACKAGE, plant_snap};
use super::hostile_places::offer;
use super::running::run;
use crate::exec::owner::row::Emptied;
use crate::exec::owner::table::list_rows;
use crate::exec::owner::{NotOffered, OwnerError, OwnerTools};
use crate::model::OwnerCommand;
use crate::safety::System;

const DUMP: &str = "/usr/bin/env > variables";
const DUMP_OF_THE_QUESTION: &str = "/usr/bin/env > variables-of-the-question";

fn act_as_root_with_the_home_of_somebody(system: &MadeUpSystem) -> OwnerTools {
    let mut tools = system.tools_of_root();
    tools.kept = vec![
        ("HOME", "/home/somebody".into()),
        ("LOGNAME", "somebody".into()),
        ("TMPDIR", "/home/somebody/tmp".into()),
        ("USER", "somebody".into()),
    ];
    tools
}

fn expect_root_alone(system: &MadeUpSystem, file: &str) {
    let variables = system.read(file);
    let home = format!("HOME={}", system.in_root("root").display());
    for expected in [home.as_str(), "USER=root", "LOGNAME=root"] {
        let mut lines = variables.lines();
        assert!(lines.any(|line| line == expected), "{variables}");
    }
    for of_somebody in ["somebody", "TMPDIR"] {
        assert!(!variables.contains(of_somebody), "{variables}");
    }
}

fn prepare_pacman() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root("var/cache/pacman/pkg"), 10);
    let script =
        format!("[ \"$1\" = --remove ] && exec {DUMP}\n{DUMP_OF_THE_QUESTION}\n{OLD_PACKAGE}");
    system.add_system_program("paccache", &script);
    system
}

#[test]
fn a_command_and_a_question_of_root_get_nothing_of_the_account() {
    let system = prepare_pacman();
    let tools = act_as_root_with_the_home_of_somebody(&system);
    let found = offer(&system, &tools, OwnerCommand::PacmanCache);
    assert_eq!(found.why_it_cannot_run, None);
    expect_root_alone(&system, "variables-of-the-question");
    run(&tools, &found.target).unwrap();
    expect_root_alone(&system, "variables");
}

#[test]
fn nothing_is_started_when_the_entry_of_root_is_missing() {
    let system = prepare_pacman();
    let mut tools = act_as_root_with_the_home_of_somebody(&system);
    let target = offer(&system, &tools, OwnerCommand::PacmanCache).target;
    fs::remove_file(system.root.join("variables-of-the-question")).unwrap();
    tools.entry_of_root = None;
    plant_snap(&system);
    system.add_system_program("snap", DUMP_OF_THE_QUESTION);
    system.fill(&system.in_root("var/cache/apt/archives"), 10);
    system.add_system_program("apt-get", DUMP);
    for command in [
        OwnerCommand::AptClean,
        OwnerCommand::PacmanCache,
        OwnerCommand::SnapOldRevisions,
    ] {
        let refused = system.offer_with(&tools, command);
        let reason = OwnerError::NoEntryOfRoot.to_string();
        assert_eq!(refused, Err(NotOffered::Unknown(reason)));
    }
    let error = run(&tools, &target).unwrap_err();
    assert!(matches!(error, OwnerError::NoEntryOfRoot), "{error}");
    assert!(!system.root.join("variables").exists());
    assert!(!system.root.join("variables-of-the-question").exists());
}

#[test]
fn a_command_of_a_person_is_never_offered_asked_or_started_as_root() {
    let rows = list_rows().filter(|row| row.system == System::CURRENT);
    let of_a_person = rows.filter(|row| !row.needs_administrator && row.starts_a_program());
    let mut checked = 0;
    for row in of_a_person {
        let system = MadeUpSystem::new();
        system.add_user_program(row.program, "true > started");
        let refused = system.offer_with(&system.tools_of_root(), row.command);
        let is_about_a_folder = row.empties != Emptied::Nothing;
        let is_left = matches!(refused, Err(NotOffered::LeftToItsAccount(_)));
        assert_eq!(is_left, !is_about_a_folder, "{row:?}");
        let place = row.empties.write();
        let place = match place.strip_prefix("~/") {
            Some(below) => system.in_home(below),
            None => system.in_root(place.trim_start_matches('/')),
        };
        if is_about_a_folder {
            system.fill(&place, 10);
        }
        let target = system.offer_only(row.command);
        let refused = system.offer_with(&system.tools_of_root(), row.command);
        assert!(
            matches!(refused, Err(NotOffered::LeftToItsAccount(_))),
            "{refused:?}"
        );
        let error = run(&system.tools_of_root(), &target).unwrap_err();
        assert!(matches!(error, OwnerError::LeftToItsAccount), "{error}");
        assert!(!system.root.join("started").exists(), "{row:?}");
        run(&system.tools(), &target).unwrap();
        assert!(system.root.join("started").exists(), "{row:?}");
        checked += 1;
    }
    assert_eq!(checked, 7);
}
