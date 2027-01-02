use std::fs;

use super::computer::TestComputer;
use crate::journal::Outcome;
use crate::model::{Item, Risk};
use crate::providers::{CHANGES, find_upkeep_detail};
use crate::safety::Guard;

const TASK: &str = "file-types";
const ACME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-acme"><glob pattern="*.acme"/></mime-type>
</mime-info>"#;

fn with_a_package_that_explains_acme() -> TestComputer {
    let computer = TestComputer::with_a_new_file_type();
    fs::write(computer.find_types().join("packages/acme.xml"), ACME).unwrap();
    computer
}

fn add_type(computer: &TestComputer, name: &str) {
    let file = computer.find_types().join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "<mime-type/>").unwrap();
}

fn read_reasons(item: &Item) -> String {
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    reasons.join("\n")
}

#[test]
fn what_a_package_explains_is_written_again_and_changes_no_choice() {
    let mut computer = with_a_package_that_explains_acme();
    add_type(&computer, "application/x-acme.xml");
    computer.scan();
    let item = computer.find(TASK);
    assert!(item.preselected && item.risk == Risk::Safe, "{item:?}");
}

#[test]
fn a_file_that_the_command_would_delete_is_named_and_the_task_is_not_selected() {
    let mut computer = with_a_package_that_explains_acme();
    add_type(&computer, "application/x-acme.xml");
    add_type(&computer, "image/x-mine.xml");
    computer.scan();
    let item = computer.find(TASK);
    assert!(!item.preselected && item.risk == Risk::Data, "{item:?}");
    let reasons = read_reasons(item);
    assert!(reasons.contains("image/x-mine.xml"), "{reasons}");
    assert!(!reasons.contains("x-acme"), "{reasons}");
    let changes = find_upkeep_detail(item, CHANGES).unwrap();
    assert!(changes.contains("deletes"), "{changes}");
}

#[test]
fn a_file_that_appeared_after_the_list_stops_the_command() {
    let mut computer = with_a_package_that_explains_acme();
    computer.scan();
    add_type(&computer, "image/x-mine.xml");
    let applied = computer.apply(&[]);
    let reason = applied.explain_skip(TASK);
    assert!(reason.contains("image/x-mine.xml"), "{reason}");
    assert!(computer.find_types().join("image/x-mine.xml").exists());
    assert_eq!(computer.system.read("updated.log"), "");
}

#[test]
fn a_person_who_read_the_name_can_choose_the_task_and_only_for_that_file() {
    let mut computer = with_a_package_that_explains_acme();
    add_type(&computer, "image/x-mine.xml");
    computer.scan();
    let item = computer.find(TASK).clone();
    computer.make_guard().still_ok(&item).unwrap();
    add_type(&computer, "text/x-other.xml");
    let reason = computer.make_guard().still_ok(&item).unwrap_err();
    assert!(reason.contains("text/x-other.xml"), "{reason}");
    fs::remove_file(computer.find_types().join("text/x-other.xml")).unwrap();
    let applied = computer.apply(&[TASK]);
    assert_eq!(*applied.outcome(TASK), Outcome::Removed);
}
