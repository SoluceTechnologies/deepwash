use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::exec::owner::registered::start::{Started, start};
use crate::exec::owner::registered::waiting::Family;
use crate::platform::{find_windows_folder, list_programs_with_parents};

fn start_the_command_prompt(arguments: &str) -> Started {
    let windows: PathBuf = find_windows_folder().unwrap();
    let prompt = windows.join("System32").join("cmd.exe");
    start(prompt.to_str().unwrap(), arguments, &windows).unwrap()
}

#[test]
fn what_is_started_gets_its_arguments_as_they_are_and_tells_its_code() {
    let started = start_the_command_prompt("/d /c if \"a b\"==\"a b\" exit 7");
    while !started.has_ended() {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(started.read_code(), Some(7));
}

#[test]
fn a_program_that_outlives_the_first_one_is_still_seen() {
    let before = list_programs_with_parents();
    let started = start_the_command_prompt("/d /c start /b ping -n 4 127.0.0.1");
    let first = started.identify();
    let mut family = Family::new(first, before.into_iter().map(|(program, _)| program));
    let mut was_seen_alone = false;
    loop {
        let mut running = list_programs_with_parents();
        let has_ended = started.has_ended();
        running.retain(|(program, _)| !has_ended || *program != first);
        let is_open = family.has_a_running_member(&running);
        was_seen_alone |= has_ended && is_open;
        if has_ended && !is_open {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(was_seen_alone);
}

#[test]
fn a_program_that_is_not_there_is_an_error() {
    let windows = find_windows_folder().unwrap();
    let missing = windows.join("no such program.exe");
    assert!(start(missing.to_str().unwrap(), "", &windows).is_err());
}
