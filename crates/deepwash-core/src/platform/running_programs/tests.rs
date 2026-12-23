use std::env;
use std::process::{Command, Stdio};

use tempfile::TempDir;

use super::RunningPrograms;
use crate::platform::resolve_path;

const STARTED_INSIDE: &str = "DEEPWASH_TEST_STARTED_INSIDE";
const NAME_OF_TEST_STARTED_INSIDE: &str =
    "platform::running_programs::tests::deepwash_and_the_programs_that_wait_for_it_do_not_count";

#[test]
fn a_program_is_found_by_its_working_folder() {
    let sandbox = TempDir::new().unwrap();
    let used = resolve_path(sandbox.path()).unwrap().join("used");
    let idle = resolve_path(sandbox.path()).unwrap().join("use");
    std::fs::create_dir_all(used.join("inside")).unwrap();
    std::fs::create_dir(&idle).unwrap();
    let mut program = Command::new(if cfg!(windows) { "cmd" } else { "cat" })
        .current_dir(used.join("inside"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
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
