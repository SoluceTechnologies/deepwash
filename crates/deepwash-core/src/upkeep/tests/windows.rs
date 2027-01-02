use std::time::{Duration, SystemTime};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::applications::RegistryView;
use crate::exec::LAST_OPTIMIZATIONS;
use crate::platform::RegistryValue;
use crate::upkeep::checks::windows::{optimization, restart, startup};

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RESTART: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";

fn start_with(commands: &[&str]) -> TestComputer {
    let mut computer = TestComputer::new();
    computer.write("Program Files/Acme Tools/acme.exe", "");
    let values = commands.iter().enumerate().map(|(number, command)| {
        let text = Some(computer.fill(command));
        RegistryValue {
            name: format!("Entry {number}"),
            text,
        }
    });
    let values = Some(values.collect());
    computer
        .registry
        .push((RegistryView::Machine32, RUN.into(), values));
    let folder = computer.root.join("Program Files");
    computer.set_variable("ProgramFiles", folder.to_str().unwrap());
    computer
}

fn write_event(days_ago: u64, work: &str) -> String {
    let date = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
    let date = OffsetDateTime::from(date).format(&Rfc3339).unwrap();
    format!(
        "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
         <Provider Name='Microsoft-Windows-Defrag'/><EventID Qualifiers='0'>258</EventID>\
         <TimeCreated SystemTime='{date}'/></System>\
         <EventData><Data>{work}</Data><Data>Acme (C:)</Data></EventData></Event>\r\n"
    )
}

#[test]
fn a_program_is_found_in_every_form_of_a_command() {
    let computer = start_with(&[
        "\"{root}/Program Files/Acme Tools/acme.exe\" --quiet",
        "{root}/Program Files/Acme Tools/acme.exe --quiet",
        "{root}/Program Files/Acme Tools/acme --quiet",
        "\"%ProgramFiles%/Acme Tools/acme.exe\"",
        "",
    ]);
    assert_not_needed(&computer.check(startup::check));
}

#[test]
fn a_program_that_is_gone_is_named_without_its_arguments() {
    let computer = start_with(&[
        "\"{root}/Program Files/Old/old.exe\" --token made-up",
        "{root}/Program Files/Old/old.exe --token made-up",
    ]);
    let names = [
        "Entry 0: {root}/Program Files/Old/old.exe",
        "Entry 1: {root}/Program Files/Old/old.exe",
    ]
    .map(|name| computer.fill(name));
    let names = names.each_ref().map(String::as_str);
    assert_needed(&computer.check(startup::check), &names);
}

#[test]
fn an_entry_named_without_a_folder_is_counted_and_is_no_doubt() {
    let computer = start_with(&["acme-nowhere.exe --quiet"]);
    let answer = computer.check(startup::check);
    assert_not_needed(&answer);
    assert!(answer.details[0].starts_with("1 entry was left out"));
}

#[test]
fn a_command_that_cannot_be_judged_is_unknown() {
    for command in ["%NoSuchVariable%/a.exe", "100%"] {
        let computer = start_with(&[command]);
        assert_unknown(&computer.check(startup::check));
    }
    let mut computer = TestComputer::new();
    computer
        .registry
        .push((RegistryView::User, RUN.into(), None));
    assert_unknown(&computer.check(startup::check));
}

#[test]
fn a_restart_is_needed_only_when_windows_update_says_so() {
    let mut computer = TestComputer::new();
    assert_not_needed(&computer.check(restart::check));
    let key = (RegistryView::Machine64, RESTART.into(), Some(Vec::new()));
    computer.registry.push(key);
    assert_needed(&computer.check(restart::check), &[]);
}

#[test]
fn the_last_optimisation_decides() {
    for (events, check) in [
        (
            write_event(90, "retrim") + &write_event(3, "retrim"),
            assert_not_needed as fn(&_),
        ),
        (write_event(33, "retrim"), assert_unknown),
        (write_event(3, "analysis"), assert_unknown),
        (write_event(3, "Defragmentation"), assert_not_needed),
        (write_event(3, "Defragmentierung"), assert_unknown),
        (
            write_event(3, "analyse") + &write_event(90, "retrim"),
            assert_unknown,
        ),
        (
            write_event(3, "retrim") + &write_event(2, "analyse"),
            assert_not_needed,
        ),
        (String::new(), assert_unknown),
        ("<Event garbage".into(), assert_unknown),
    ] {
        let mut computer = TestComputer::new();
        computer.answer(&LAST_OPTIMIZATIONS, &events);
        check(&computer.check(optimization::check));
    }
    let mut computer = TestComputer::new();
    let events = write_event(3, "analysis") + &write_event(40, "retrim");
    computer.answer(&LAST_OPTIMIZATIONS, &events);
    assert_needed(&computer.check(optimization::check), &[]);
}
