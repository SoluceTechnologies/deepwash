use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::own_programs::{OwnPrograms, read_other_programs};
use crate::exec::probe::run::{Limits, run_within};
use crate::exec::probe::{ProbeError, Program};
use crate::model::CancelToken;
use crate::platform::{RunningPrograms, resolve_path};

const LARGEST_PROCESS_ID: u32 = u32::MAX;

fn wait_until(is_true: impl Fn() -> bool) {
    let gives_up = Instant::now() + LONG_ENOUGH;
    while !is_true() {
        assert!(Instant::now() < gives_up);
        thread::sleep(Duration::from_millis(5));
    }
}

fn start_waiting_program(folder: &Path) -> Command {
    let mut command = Command::new(if cfg!(windows) { "cmd" } else { "cat" });
    command
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    command
}

#[test]
fn a_probe_and_its_own_children_do_not_use_the_folder_they_ask_about() {
    let sandbox = TempDir::new().unwrap();
    let folder = resolve_path(sandbox.path()).unwrap();
    let inner = folder.join("inner");
    std::fs::create_dir(&inner).unwrap();
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/c", "cd inner && ping -n 60 127.0.0.1"]);
        command
    } else {
        let mut command = Command::new("sh");
        command.args(["-c", "(cd inner && sleep 60; true); true"]);
        command
    };
    command.current_dir(&folder);
    let limits = Limits {
        answers_with_messages: false,
        time: LONG_ENOUGH,
        output_bytes: 1_000_000,
        accepts_code: &|_| false,
    };
    let cancel = CancelToken::new();
    thread::scope(|scope| {
        let probe = scope.spawn(|| run_within(Program::Git, command, Vec::new(), &limits, &cancel));
        let is_used = |programs: Option<RunningPrograms>, folder: &Path| {
            programs.unwrap().find_inside(folder).is_some()
        };
        wait_until(|| is_used(RunningPrograms::read(), &inner));
        assert!(!is_used(read_other_programs(), &folder));

        let mut other = start_waiting_program(&inner).spawn().unwrap();
        let is_other_seen = is_used(read_other_programs(), &folder);
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(is_other_seen, "a program that is not a probe counts");

        cancel.cancel();
        let outcome = probe.join().unwrap();
        assert!(matches!(outcome, Err(ProbeError::Cancelled { .. })));
    });
}

#[test]
fn a_probe_that_ends_while_the_programs_are_read_is_still_known() {
    let programs = OwnPrograms::new();
    let watch = programs.watch();
    programs.start(|| Ok(()), |()| LARGEST_PROCESS_ID).unwrap();
    programs.forget(LARGEST_PROCESS_ID);
    assert!(watch.list_seen().contains(&LARGEST_PROCESS_ID));
}

#[test]
fn programs_start_side_by_side() {
    let programs = &OwnPrograms::new();
    let (first_starts, first_has_started) = mpsc::channel();
    let (second_ends, second_has_ended) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || {
            let start = || {
                first_starts.send(()).unwrap();
                second_has_ended.recv_timeout(LONG_ENOUGH).unwrap();
                Ok(())
            };
            programs.start(start, |()| LARGEST_PROCESS_ID - 1).unwrap();
        });
        first_has_started.recv().unwrap();
        programs
            .start(|| Ok(()), |()| LARGEST_PROCESS_ID - 2)
            .unwrap();
        second_ends.send(()).unwrap();
    });
    programs.forget(LARGEST_PROCESS_ID - 1);
    programs.forget(LARGEST_PROCESS_ID - 2);
}

#[test]
fn a_probe_that_starts_while_the_programs_are_read_is_waited_for() {
    let programs = &OwnPrograms::new();
    let (starts, has_started) = mpsc::channel();
    let watch = programs.watch();
    thread::scope(|scope| {
        scope.spawn(move || {
            let start = || {
                starts.send(()).unwrap();
                thread::sleep(Duration::from_millis(100));
                Ok(())
            };
            programs.start(start, |()| LARGEST_PROCESS_ID - 3).unwrap();
        });
        has_started.recv().unwrap();
        assert!(watch.list_seen().contains(&(LARGEST_PROCESS_ID - 3)));
    });
    programs.forget(LARGEST_PROCESS_ID - 3);
}
