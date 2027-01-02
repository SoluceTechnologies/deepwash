use std::ffi::{OsStr, OsString};
use std::io;
use std::process::Command;

use crate::exec::owner::environment::{Environment, RunBy};
use crate::exec::owner::tools::choose_entry_of_root;
use crate::platform::AccountEntry;

const SEARCH_PATH: &str = "/usr/bin:/bin";

fn write_entry() -> AccountEntry {
    AccountEntry {
        name: "root".into(),
        home: "/root".into(),
    }
}

fn list_variables_of_somebody() -> Vec<(&'static str, OsString)> {
    vec![
        ("HOME", "/home/somebody".into()),
        ("LOGNAME", "somebody".into()),
        ("TMPDIR", "/home/somebody/tmp".into()),
        ("USER", "somebody".into()),
    ]
}

fn list_what_a_command_gets(environment: &Environment) -> Vec<(String, String)> {
    let mut command = Command::new("made-up-program");
    command.env("HOME", "/elsewhere").env("LD_PRELOAD", "a.so");
    environment.replace_that_of(&mut command);
    let read = |text: &OsStr| text.to_str().unwrap().to_string();
    let given = command.get_envs();
    let given = given.filter_map(|(name, value)| Some((read(name), read(value?))));
    given.collect()
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_string(), value.to_string())
}

#[test]
fn a_program_of_root_gets_the_home_of_root_and_no_temporary_folder_of_the_account() {
    let entry = write_entry();
    let somebody = list_variables_of_somebody();
    let chosen = Environment::choose(RunBy::Root(Some(&entry)), &somebody, SEARCH_PATH.into());
    let expected = [
        pair("HOME", "/root"),
        pair("LC_ALL", "C.UTF-8"),
        pair("LOGNAME", "root"),
        pair("PATH", SEARCH_PATH),
        pair("USER", "root"),
    ];
    assert_eq!(list_what_a_command_gets(&chosen.unwrap()), expected);
}

#[test]
fn without_the_entry_of_root_there_is_no_environment() {
    let somebody = list_variables_of_somebody();
    let chosen = Environment::choose(RunBy::Root(None), &somebody, SEARCH_PATH.into());
    assert!(chosen.is_none());
}

#[test]
fn a_program_of_the_person_keeps_the_home_and_the_temporary_folder() {
    let somebody = list_variables_of_somebody();
    let chosen = Environment::choose(RunBy::ThePerson, &somebody, SEARCH_PATH.into());
    let given = list_what_a_command_gets(&chosen.unwrap());
    for kept in [
        pair("HOME", "/home/somebody"),
        pair("TMPDIR", "/home/somebody/tmp"),
        pair("USER", "somebody"),
    ] {
        assert!(given.contains(&kept), "{given:?}");
    }
    assert_eq!(given.len(), 6);
}

#[test]
fn sudo_gets_a_path_and_a_language_only() {
    let given = list_what_a_command_gets(&Environment::of_sudo(SEARCH_PATH.into()));
    assert_eq!(
        given,
        [pair("LC_ALL", "C.UTF-8"), pair("PATH", SEARCH_PATH)]
    );
}

#[test]
fn the_home_of_root_comes_from_its_entry_and_never_from_the_session() {
    let entry = choose_entry_of_root(true, || Ok(Some(write_entry())));
    assert_eq!(entry, Some(write_entry()));
    assert_eq!(
        choose_entry_of_root(false, || panic!("read for a person")),
        None
    );
    let relative = AccountEntry {
        home: "root".into(),
        ..write_entry()
    };
    assert_eq!(choose_entry_of_root(true, || Ok(Some(relative))), None);
    assert_eq!(choose_entry_of_root(true, || Ok(None)), None);
    let failing = || Err(io::ErrorKind::PermissionDenied.into());
    assert_eq!(choose_entry_of_root(true, failing), None);
}
