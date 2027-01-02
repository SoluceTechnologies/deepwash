use super::computer::{
    TestComputer, assert_does_not_apply, assert_needed, assert_not_needed, assert_unknown,
};
use crate::exec::{FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER};
use crate::upkeep::Need;
use crate::upkeep::checks::linux::services::{check_system, check_user};

const TWO_FAILED: &str = "acme-sync.service loaded failed failed Acme synchronisation\n\
    srv-acme.mount    loaded failed failed /srv/acme\n";

#[test]
fn failed_services_are_named() {
    let mut computer = TestComputer::with_systemd();
    computer.answer(&FAILED_SERVICES, TWO_FAILED);
    computer.answer(&FAILED_SERVICES_OF_THE_USER, "");
    let answer = computer.check(check_system);
    assert_needed(&answer, &["acme-sync.service", "srv-acme.mount"]);
    assert_eq!(answer.need, Need::Needed("2 services have failed".into()));
    assert_not_needed(&computer.check(check_user));
}

#[test]
fn root_does_not_ask_about_the_services_of_a_person() {
    let mut computer = TestComputer::with_systemd();
    computer.is_administrator = true;
    computer.answer(&FAILED_SERVICES, TWO_FAILED);
    computer.answer(&FAILED_SERVICES_OF_THE_USER, TWO_FAILED);
    assert_does_not_apply(&computer.check(check_user));
    assert!(matches!(computer.check(check_system).need, Need::Needed(_)));
}

#[test]
fn without_systemd_the_question_has_no_meaning() {
    let mut computer = TestComputer::new();
    computer.answer(&FAILED_SERVICES, TWO_FAILED);
    assert_does_not_apply(&computer.check(check_system));
}

#[test]
fn a_line_in_another_form_is_a_doubt_and_never_a_failed_service() {
    let mut computer = TestComputer::with_systemd();
    computer.answer(&FAILED_SERVICES, "0 loaded units listed.\n");
    assert_unknown(&computer.check(check_system));
}

#[test]
fn names_of_services_are_cleaned() {
    let mut computer = TestComputer::with_systemd();
    let hostile = "acme\u{1b}[2J\u{202e}.service loaded failed failed Acme\n";
    computer.answer(&FAILED_SERVICES, hostile);
    let answer = computer.check(check_system);
    assert_needed(&answer, &["acme\u{fffd}[2J\u{fffd}.service"]);
}

#[test]
fn a_long_list_is_cut_and_says_how_many_are_left_out() {
    let mut computer = TestComputer::with_systemd();
    let lines = (1..=13).map(|number| format!("acme{number}.service loaded failed failed A\n"));
    computer.answer(&FAILED_SERVICES, &lines.collect::<String>());
    let answer = computer.check(check_system);
    assert_eq!(answer.details.len(), 11);
    assert_eq!(answer.details[10], "and 3 others");
    assert_eq!(answer.need, Need::Needed("13 services have failed".into()));
}

#[test]
fn a_long_name_is_cut() {
    let mut computer = TestComputer::with_systemd();
    let name = "é".repeat(5_000);
    let line = format!("{name}.service loaded failed failed A\n");
    computer.answer(&FAILED_SERVICES, &line);
    let answer = computer.check(check_system);
    assert_eq!(answer.details[0].chars().count(), 201);
}
