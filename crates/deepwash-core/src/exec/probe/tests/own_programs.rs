use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::own_programs::{Watch, forget, read_other_programs, start_known};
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
        time: LONG_ENOUGH,
        output_bytes: 1_000_000,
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
    let watch = Watch::start();
    start_known(|| Ok(()), |()| LARGEST_PROCESS_ID).unwrap();
    forget(LARGEST_PROCESS_ID);
    assert!(watch.list_seen().contains(&LARGEST_PROCESS_ID));
}
