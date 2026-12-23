use std::collections::HashSet;
use std::env;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use tempfile::TempDir;

use super::{RunningProgram, RunningPrograms};
use crate::platform::resolve_path;
use crate::safety::tests::fixtures::link_to_folder;

const STARTED_INSIDE: &str = "DEEPWASH_TEST_STARTED_INSIDE";
const NAME_OF_TEST_STARTED_INSIDE: &str =
    "platform::running_programs::tests::deepwash_and_the_programs_that_wait_for_it_do_not_count";

fn start_waiting_program(folder: &Path) -> Child {
    Command::new(if cfg!(windows) { "cmd" } else { "cat" })
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn a_program_started_through_a_link_is_found_in_the_real_folder() {
    let sandbox = TempDir::new().unwrap();
    let real = resolve_path(sandbox.path()).unwrap().join("real");
    let link = sandbox.path().join("link");
    std::fs::create_dir_all(real.join("inside")).unwrap();
    link_to_folder(&real, &link);
    let mut program = start_waiting_program(&link.join("inside"));
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&real).is_some());
}

#[test]
fn a_program_is_found_by_its_working_folder() {
    let sandbox = TempDir::new().unwrap();
    let used = resolve_path(sandbox.path()).unwrap().join("used");
    let idle = resolve_path(sandbox.path()).unwrap().join("use");
    std::fs::create_dir_all(used.join("inside")).unwrap();
    std::fs::create_dir(&idle).unwrap();
    let mut program = start_waiting_program(&used.join("inside"));
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&used).is_some());
    assert!(programs.find_inside(&used.join("inside")).is_some());
    assert_eq!(programs.find_inside(&idle), None);
}

#[test]
fn deepwash_and_the_programs_that_wait_for_it_do_not_count() {
    if env::var_os(STARTED_INSIDE).is_some() {
        let own_folder = env::current_dir().unwrap();
        let programs = RunningPrograms::read().unwrap();
        assert_eq!(programs.find_inside(&own_folder), None);
        return;
    }
    let sandbox = TempDir::new().unwrap();
    let own_program = env::current_exe().unwrap();
    let mut command = if cfg!(windows) {
        Command::new(own_program)
    } else {
        let mut waiting_shell = Command::new("sh");
        waiting_shell
            .args(["-c", "\"$0\" \"$@\"; exit $?"])
            .arg(own_program);
        waiting_shell
    };
    let output = command
        .args(["--exact", NAME_OF_TEST_STARTED_INSIDE])
        .current_dir(sandbox.path())
        .env(STARTED_INSIDE, "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

const DEEPWASH: u32 = 100;
const PROBE: u32 = 200;
const ENDED_PROBE: u32 = 201;
const START_OF_DEEPWASH: u64 = 50;
const START_OF_PROBE: u64 = 70;

fn describe_program(id: u32, parent_id: u32, start_time: u64) -> RunningProgram {
    RunningProgram {
        id,
        parent_id: Some(parent_id),
        start_time,
        name: id.to_string(),
        normalized_places: Vec::new(),
    }
}

fn list_others(programs: Vec<RunningProgram>) -> Vec<u32> {
    let mut running = RunningPrograms {
        own_id: DEEPWASH,
        own_start_time: START_OF_DEEPWASH,
        programs,
    };
    running.leave_out_children(&HashSet::from([PROBE, ENDED_PROBE]));
    running.programs.iter().map(|program| program.id).collect()
}

#[test]
fn what_a_probe_started_does_not_count() {
    let programs = vec![
        describe_program(PROBE, DEEPWASH, START_OF_PROBE),
        describe_program(1, PROBE, START_OF_PROBE),
        describe_program(2, 1, START_OF_PROBE + 1),
        describe_program(3, ENDED_PROBE, START_OF_PROBE),
    ];
    assert!(list_others(programs).is_empty());
}

#[test]
fn a_program_older_than_the_probe_that_reused_the_id_of_its_parent_counts() {
    let programs = vec![
        describe_program(PROBE, DEEPWASH, START_OF_PROBE),
        describe_program(1, PROBE, START_OF_PROBE - 1),
        describe_program(2, 1, START_OF_PROBE + 1),
    ];
    assert_eq!(list_others(programs), [1, 2]);
}

#[test]
fn a_program_older_than_deepwash_counts_whatever_identifiers_it_shows() {
    let programs = vec![
        describe_program(1, ENDED_PROBE, START_OF_DEEPWASH - 1),
        describe_program(PROBE, DEEPWASH, START_OF_DEEPWASH - 1),
    ];
    assert_eq!(list_others(programs), [1, PROBE]);
}
