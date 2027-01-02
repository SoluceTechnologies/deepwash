use super::computer::{ONE_FAILED, TYPES, TestComputer};
use crate::model::{ScanEvent, Selection, State, Target};
use crate::providers::{
    ANSWER, CHANGES, FOUND, SHOWS_MORE, Usefulness, find_upkeep_detail, is_upkeep_report, read_need,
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
fn a_slow_check_is_told_once_and_the_others_do_not_wait_for_it() {
    let computer = TestComputer::with_a_new_file_type();
    (computer.system).add_system_program("systemctl", "exec /bin/sleep 2.5");
    let events = computer.list_events();
    let is_waiting = |event: &ScanEvent| matches!(event, ScanEvent::Waits(_));
    assert_eq!(events.iter().filter(|event| is_waiting(event)).count(), 1);
    let is_about_types =
        |event: &ScanEvent| matches!(event, ScanEvent::Item(item) if item.id == "file-types");
    let waits = events.iter().position(is_waiting).unwrap();
    assert!(events.iter().position(is_about_types).unwrap() < waits);
}

#[test]
fn what_nothing_can_tell_is_available_and_not_ticked() {
    let mut computer = TestComputer::new();
    computer.system.add_user_program("resolvectl", "exit 1");
    computer.scan();
    let item = computer.find("dns-cache");
    assert_eq!(item.state, State::Available);
    assert!(!item.preselected);
    assert_eq!(read_need(item), Some(Usefulness::OnRequest));
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].starts_with("only useful when"), "{reasons:?}");
    let Target::Owner { place, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(*place, None);
    let words = item.target.find_command_line().unwrap();
    assert!(words[0].ends_with("/user-bin/resolvectl"), "{words:?}");
    assert_eq!(words[1..], ["flush-caches"]);
}

#[test]
fn what_is_not_needed_is_listed_with_its_reason_and_cannot_be_ticked() {
    let mut computer = TestComputer::new();
    computer.scan();
    let item = computer.find("file-types");
    let State::Skipped(reason) = &item.state else {
        panic!("{item:?}");
    };
    assert_eq!(Some(reason.text.as_str()), find_upkeep_detail(item, ANSWER));
    assert_eq!(read_need(item), Some(Usefulness::NotNeeded));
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
    assert_eq!(read_need(report), Some(Usefulness::Needed));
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
    assert_eq!(read_need(&items[0]), Some(Usefulness::Needed));
    assert_eq!(read_need(&items[first_report]), Some(Usefulness::Needed));
    assert_eq!(
        read_need(items.last().unwrap()),
        Some(Usefulness::NotNeeded)
    );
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
    assert!(matches!(&item.state, State::Skipped(why) if why.text.contains("not installed")));
    assert!(!item.preselected);
}

#[test]
fn the_checks_and_the_commands_speak_of_the_same_folder() {
    use crate::exec::{Emptied, find_owner_row};
    use crate::model::OwnerCommand;
    use crate::safety::System;

    let row = find_owner_row(OwnerCommand::UpdateFileTypes, System::Linux).unwrap();
    assert_eq!(row.empties, Emptied::WritesIn("~/.local/share/mime"));
    assert_eq!(row.write_folder(), format!("~/{TYPES}"));
}

#[test]
fn administrator_tasks_are_never_preselected() {
    use super::super::item::describe;
    use crate::exec::OwnerFolders;
    use crate::model::{CancelToken, OwnerCommand};
    use crate::safety::System;
    use crate::upkeep::{Finding, Need, UpkeepAction, UpkeepTask};

    static NEEDED_TASK: UpkeepTask = UpkeepTask {
        id: "dns-cache",
        name: "A made-up task",
        system: System::MacOs,
        why: "It is made up",
        source: "https://docs.example/page",
        action: UpkeepAction::Command {
            command: OwnerCommand::ForgetNames,
            changes: "Nothing real",
        },
    };
    let computer = TestComputer::new();
    computer.system.add_system_program("sudo", "exit 1");
    computer.system.add_system_program("killall", "exit 1");
    let home = &computer.workshop.home.dirs.home;
    let folders = OwnerFolders {
        home,
        local_data: home,
        only_entry: None,
    };
    let offers = computer.system.tools().search(
        OwnerCommand::ForgetNames,
        System::MacOs,
        &folders,
        &CancelToken::new(),
    );
    let finding = Finding {
        task: &NEEDED_TASK,
        need: Need::Needed("It is needed".into()),
        details: Vec::new(),
        hindrance: None,
    };
    let offer = offers.ok().unwrap().found.remove(0);
    let item = describe(&finding, Some(Ok(offer))).unwrap();
    assert_eq!(item.state, State::Available);
    assert!(item.target.needs_a_password() && !item.preselected);
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    assert!(reasons[0].contains("administrator"), "{reasons:?}");
}
