use super::computer::{ONE_FAILED, TYPES, TestComputer};
use crate::model::{Selection, State, Target};
use crate::providers::{
    ANSWER, CHANGES, FOUND, SHOWS_MORE, find_upkeep_detail, is_upkeep_report, read_need,
};

#[test]
fn what_is_needed_and_asks_no_password_is_ticked() {
    let mut computer = TestComputer::with_a_new_file_type();
    let plan = computer.scan();
    let selection = Selection::preselected(plan);
    let ticked = plan.items.iter().filter(|item| selection.holds(item));
    let ticked: Vec<&str> = ticked.map(|item| item.id.as_str()).collect();
    assert_eq!(ticked, ["file-types"]);
    let item = computer.find("file-types");
    let words = item.target.find_command_line().unwrap();
    assert!(words[0].ends_with("/user-bin/update-mime-database"));
    assert_eq!(words[1], computer.find_types().to_str().unwrap());
    assert_eq!(words.len(), 2);
    assert_eq!(item.find_path(), Some(computer.find_types().as_path()));
}

#[test]
fn administrator_tasks_are_never_preselected() {
    let mut computer = TestComputer::new();
    computer.system.add_system_program("sudo", "exit 1");
    computer.system.add_system_program("resolvectl", "exit 1");
    computer.scan();
    let item = computer.find("dns-cache");
    assert_eq!(item.state, State::Available);
    assert!(!item.preselected);
    assert_eq!(read_need(item), Some("on_request"));
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    assert!(reasons[0].starts_with("only useful when"), "{reasons:?}");
    assert!(reasons[1].contains("administrator"), "{reasons:?}");
    let Target::Owner { place, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(*place, None);
    let words = item.target.find_command_line().unwrap();
    assert_eq!(
        (words[0].as_str(), words[2].as_str()),
        ("sudo", "flush-caches")
    );
}

#[test]
fn what_is_not_needed_is_listed_with_its_reason_and_cannot_be_ticked() {
    let mut computer = TestComputer::new();
    computer.scan();
    let item = computer.find("file-types");
    let State::Skipped(reason) = &item.state else {
        panic!("{item:?}");
    };
    assert_eq!(Some(reason.as_str()), find_upkeep_detail(item, ANSWER));
    assert_eq!(read_need(item), Some("not_needed"));
    assert!(find_upkeep_detail(item, CHANGES).is_some());
    let mut selection = Selection::default();
    let plan = &computer.workshop.plan;
    let refused = selection.tick_what_may_go(plan, &["file-types".to_string()]);
    assert_eq!(refused.len(), 1);
}

#[test]
fn a_report_is_never_available_and_names_what_it_found() {
    let mut computer = TestComputer::new();
    computer.system.add_system_program("systemctl", ONE_FAILED);
    computer.scan();
    let report = computer.find("failed-services");
    assert!(is_upkeep_report(report));
    assert!(matches!(report.state, State::Skipped(_)));
    assert_eq!(read_need(report), Some("needed"));
    assert_eq!(find_upkeep_detail(report, FOUND), Some("acme.service"));
    assert_eq!(find_upkeep_detail(report, CHANGES), None);
    assert!(find_upkeep_detail(report, SHOWS_MORE).is_some());
    assert_eq!(report.target.find_command_line(), None);
}

#[test]
fn tasks_come_first_and_each_kind_begins_with_what_is_needed() {
    let mut computer = TestComputer::with_a_new_file_type();
    computer.system.add_system_program("systemctl", ONE_FAILED);
    let items = &computer.scan().items;
    let first_report = items.iter().position(is_upkeep_report).unwrap();
    assert!(items[first_report..].iter().all(is_upkeep_report));
    assert_eq!(read_need(&items[0]), Some("needed"));
    assert_eq!(read_need(&items[first_report]), Some("needed"));
    assert_eq!(read_need(items.last().unwrap()), Some("not_needed"));
}

#[test]
fn what_has_no_meaning_on_this_computer_is_not_listed() {
    let mut computer = TestComputer::new();
    std::fs::remove_dir_all(computer.system.in_root("run")).unwrap();
    let items = computer.scan().items.iter();
    let ids: Vec<&str> = items.map(|item| item.id.as_str()).collect();
    for id in ["dns-cache", "failed-services", "unneeded-packages-pacman"] {
        assert!(!ids.contains(&id), "{ids:?}");
    }
}

#[test]
fn a_task_without_its_program_says_so() {
    let mut computer = TestComputer::with_a_new_file_type();
    let program = "user-bin/update-mime-database";
    std::fs::remove_file(computer.system.in_root(program)).unwrap();
    computer.scan();
    let item = computer.find("file-types");
    assert!(matches!(&item.state, State::Skipped(why) if why.contains("not installed")));
    assert!(!item.preselected);
}

#[test]
fn the_checks_and_the_commands_speak_of_the_same_folder() {
    use crate::exec::{Emptied, find_owner_row};
    use crate::model::OwnerCommand;
    use crate::safety::System;

    let row = find_owner_row(OwnerCommand::UpdateFileTypes, System::Linux).unwrap();
    assert_eq!(row.empties, Emptied::OnlyWritesIn("~/.local/share/mime"));
    assert_eq!(row.write_folder(), format!("~/{TYPES}"));
}
