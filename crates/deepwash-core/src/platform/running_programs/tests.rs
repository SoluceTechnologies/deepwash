use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use tempfile::TempDir;

use super::{RunningProgram, RunningPrograms, list_places};
use crate::platform::{normalize_for_comparison, resolve_path};
use crate::safety::tests::fixtures::report_not_run;

const STARTED_INSIDE: &str = "DEEPWASH_TEST_STARTED_INSIDE";
const NAME_OF_TEST_STARTED_INSIDE: &str =
    "platform::running_programs::tests::deepwash_and_the_programs_that_wait_for_it_do_not_count";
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
    let real = resolve_path(sandbox.path()).unwrap().join("real");
    let elsewhere = resolve_path(sandbox.path()).unwrap().join("elsewhere");
    let link = sandbox.path().join("link");
    fs::create_dir(&real).unwrap();
    fs::create_dir(&elsewhere).unwrap();
    let file_name = format!("waiting{}", env::consts::EXE_SUFFIX);
    fs::copy(env::current_exe().unwrap(), real.join(&file_name)).unwrap();
    if !try_to_link_folder(&real, &link) {
        return;
    }
    let mut program = start_copy_that_waits(&link.join(&file_name), &elsewhere);
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(programs.find_inside(&real).is_some());
}

#[test]
fn a_copy_of_the_tests_waits_for_its_input_to_end() {
    if env::var_os(WAITS_FOR_INPUT).is_some() {
        io::copy(&mut io::stdin(), &mut io::sink()).unwrap();
    }
}

fn start_copy_that_waits(file: &Path, working_folder: &Path) -> Child {
    let mut command = Command::new(file);
    command
        .args(["--exact", NAME_OF_TEST_THAT_WAITS, "--nocapture"])
        .current_dir(working_folder)
        .env(WAITS_FOR_INPUT, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    loop {
        match command.spawn() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {}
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

fn list_resolved_places(working_folder: &str, file: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut asked = Vec::new();
    let places = list_places(
        Some(Path::new(working_folder)),
        Some(Path::new(file)),
        &mut |path| {
            asked.push(path.to_path_buf());
            Some(Path::new("real").join(asked.len().to_string()))
        },
    );
    (places, asked)
}

fn normalize(paths: &[&str]) -> Vec<PathBuf> {
    let paths = paths.iter().map(Path::new);
    paths.map(normalize_for_comparison).collect()
}

#[test]
fn the_folder_and_the_file_of_a_program_are_kept_as_given_and_resolved() {
    let (places, _) = list_resolved_places("folder", "file");
    let real_folder = Path::new("real").join("1");
    let real_file = Path::new("real").join("2");
    let expected = [
        Path::new("folder"),
        &real_folder,
        Path::new("file"),
        &real_file,
    ];
    assert_eq!(places, expected.map(normalize_for_comparison));
}

#[test]
fn a_path_on_a_server_is_kept_and_not_resolved() {
    for on_a_server in [
        r"\\server\share\tool.exe",
        "//server/share/tool.exe",
        r"\\?\UNC\server\share\tool.exe",
    ] {
        let (places, asked) = list_resolved_places(on_a_server, on_a_server);
        assert!(asked.is_empty(), "{on_a_server}");
        assert_eq!(places, normalize(&[on_a_server, on_a_server]));
    }
}

#[test]
fn a_verbatim_path_of_a_local_disk_is_resolved() {
    let (_, asked) = list_resolved_places(r"\\?\C:\project", r"C:\project\tool.exe");
    assert_eq!(asked.len(), 2);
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
