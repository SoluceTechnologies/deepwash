use std::collections::HashSet;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::names::ProgramNames;
use super::places::Places;
use super::{ProgramMounts, RunningProgram, RunningPrograms};
use crate::platform::resolve_path;
use crate::safety::tests::fixtures::report_not_run;

pub(crate) mod named;
#[cfg(target_os = "linux")]
mod other_namespace;

const STARTED_INSIDE: &str = "DEEPWASH_TEST_STARTED_INSIDE";
const NAME_OF_TEST_STARTED_INSIDE: &str =
    "platform::running_programs::tests::deepwash_and_the_programs_that_wait_for_it_do_not_count";
const NOTHING_MORE_TO_START: &str = "nothing";
const NAME_OF_THE_COPY: &str = "waiting";
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const WAITS_FOR_INPUT: &str = "DEEPWASH_TEST_WAITS_FOR_INPUT";
const NAME_OF_TEST_THAT_WAITS: &str =
    "platform::running_programs::tests::a_copy_of_the_tests_waits_for_its_input_to_end";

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
    fs::create_dir_all(real.join("inside")).unwrap();
    if !try_to_link_folder(&real, &link) {
        return;
    }
    let mut program = start_waiting_program(&link.join("inside"));
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&real).is_some());
}

#[test]
fn a_program_whose_file_was_started_through_a_link_is_found_in_the_real_folder() {
    let sandbox = TempDir::new().unwrap();
    let (real, elsewhere, file_name) = create_copy_of_the_tests(&sandbox);
    let link = sandbox.path().join("link");
    if !try_to_link_folder(&real, &link) {
        return;
    }
    let (mut program, _output) = start_copy_that_waits(&link.join(&file_name), &elsewhere);
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&real).is_some());
}

#[cfg(unix)]
#[test]
fn a_program_started_by_a_relative_path_is_found_by_its_file() {
    let sandbox = TempDir::new().unwrap();
    let (real, elsewhere, file_name) = create_copy_of_the_tests(&sandbox);
    let relative = Path::new("../real").join(file_name);
    let (mut program, _output) = start_copy_that_waits(&relative, &elsewhere);
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&real).is_some());
}

fn create_copy_of_the_tests(sandbox: &TempDir) -> (PathBuf, PathBuf, String) {
    let real = resolve_path(sandbox.path()).unwrap().join("real");
    let elsewhere = resolve_path(sandbox.path()).unwrap().join("elsewhere");
    fs::create_dir(&real).unwrap();
    fs::create_dir(&elsewhere).unwrap();
    let file_name = format!("{NAME_OF_THE_COPY}{}", env::consts::EXE_SUFFIX);
    fs::copy(env::current_exe().unwrap(), real.join(&file_name)).unwrap();
    (real, elsewhere, file_name)
}

#[test]
fn a_copy_of_the_tests_waits_for_its_input_to_end() {
    if env::var_os(WAITS_FOR_INPUT).is_some() {
        io::copy(&mut io::stdin(), &mut io::sink()).unwrap();
    }
}

fn start_copy_that_waits(file: &Path, working_folder: &Path) -> (Child, BufReader<ChildStdout>) {
    let mut command = Command::new(file);
    command
        .args(["--exact", NAME_OF_TEST_THAT_WAITS, "--nocapture"])
        .current_dir(working_folder)
        .env(WAITS_FOR_INPUT, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut program = start_when_written(&mut command);
    let mut output = BufReader::new(program.stdout.take().unwrap());
    assert!(output.read_line(&mut String::new()).unwrap() > 0);
    (program, output)
}

fn start_when_written(command: &mut Command) -> Child {
    let begun = Instant::now();
    loop {
        match command.spawn() {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy
                    && begun.elapsed() < LONGEST_WAIT =>
            {
                thread::sleep(Duration::from_millis(1));
            }
            started => return started.unwrap(),
        }
    }
}

fn try_to_link_folder(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_dir(target, link);
    if let Err(error) = &made {
        report_not_run(&format!("this system refuses to make a link: {error}"));
    }
    made.is_ok()
}

#[test]
fn a_program_is_found_by_its_working_folder() {
    let sandbox = TempDir::new().unwrap();
    let used = resolve_path(sandbox.path()).unwrap().join("used");
    let idle = resolve_path(sandbox.path()).unwrap().join("use");
    fs::create_dir_all(used.join("inside")).unwrap();
    fs::create_dir(&idle).unwrap();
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
    match env::var_os(STARTED_INSIDE) {
        Some(program) if program == NOTHING_MORE_TO_START => {
            return look_for_the_program_that_waits();
        }
        Some(program) => return wait_for_the_tests(Path::new(&program), NOTHING_MORE_TO_START),
        None => {}
    }
    let sandbox = TempDir::new().unwrap();
    let (real, _, file_name) = create_copy_of_the_tests(&sandbox);
    wait_for_the_tests(&real.join(file_name), env::current_exe().unwrap());
}

fn look_for_the_program_that_waits() {
    let own_folder = env::current_dir().unwrap();
    let programs = RunningPrograms::read().unwrap();
    assert_eq!(programs.find_inside(&own_folder), None);
    let waiting = &programs.programs_that_wait_for_us;
    let wanted = [NAME_OF_THE_COPY.to_string()];
    let is_found = waiting
        .iter()
        .any(|program| program.names.find_one_of(&wanted).is_some());
    assert!(
        is_found,
        "{NAME_OF_THE_COPY} does not wait for this program"
    );
    let found = programs.find_waiting_inside(&own_folder).unwrap();
    assert!(found.works_there);
    let own_file = env::current_exe().unwrap();
    let found = programs.find_waiting_inside(&own_file).unwrap();
    assert!(!found.works_there);
}

fn wait_for_the_tests(program: &Path, next: impl AsRef<OsStr>) {
    let mut command = Command::new(program);
    command
        .args(["--exact", NAME_OF_TEST_STARTED_INSIDE, "--nocapture"])
        .env(STARTED_INSIDE, next)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if env::var_os(STARTED_INSIDE).is_none() {
        command.current_dir(program.parent().unwrap());
    }
    let output = start_when_written(&mut command).wait_with_output().unwrap();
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
        names: ProgramNames::read(OsStr::new(&id.to_string()), None),
        working_folder: Places::default(),
        file: Places::default(),
    }
}

fn list_others(programs: Vec<RunningProgram>) -> Vec<u32> {
    let mut running = RunningPrograms {
        own_id: DEEPWASH,
        own_start_time: START_OF_DEEPWASH,
        programs,
        programs_that_wait_for_us: Vec::new(),
        mounts: ProgramMounts::read(),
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
