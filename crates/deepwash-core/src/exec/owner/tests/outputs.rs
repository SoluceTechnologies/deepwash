use std::fs::{self, File};
use std::io;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::MadeUpSystem;
use super::running::{prepare_uv, run};
use crate::exec::owner::at_work::AtWork;
use crate::exec::owner::output::Output;
use crate::exec::owner::private_file::PrivateFile;
use crate::exec::owner::wait::{run_to_its_end, run_with_outputs};
use crate::exec::owner::{LastWords, OwnerError, list_commands_at_work};
use crate::model::OwnerCommand;

#[test]
fn a_command_without_a_place_for_its_output_runs_all_the_same() {
    let system = MadeUpSystem::new();
    let full = || File::options().append(true).open("/dev/full").unwrap();
    let full_disk = || {
        let file = PrivateFile {
            kept: full(),
            given: full(),
        };
        file.check_has_room().map(|()| file)
    };
    let refused = || Err(io::ErrorKind::PermissionDenied.into());
    for outputs in [
        [Output::keep_in(refused()), Output::keep_in(refused())],
        [Output::keep_in(full_disk()), Output::keep_in(full_disk())],
    ] {
        let mut command = Command::new("/bin/sh");
        command.current_dir(&system.root).args([
            "-c",
            "echo one || exit 7; echo two >&2 || exit 8; echo ran >> ran; exit 3",
        ]);
        let limit = Duration::from_secs(60);
        let ended = run_with_outputs(&mut command, "tool", limit, None, outputs).unwrap();
        assert_eq!(ended.status.code(), Some(3));
        let words = LastWords::read(ended.message.as_deref(), ended.output.as_deref(), &[]);
        assert!(words.to_string().contains("are not known"), "{words}");
    }
    assert_eq!(system.read("ran"), "ran\nran\n");
}

#[test]
fn a_command_that_is_too_slow_goes_on_and_is_not_known() {
    let started = Instant::now();
    let limit = Duration::from_millis(300);
    let system = MadeUpSystem::new();
    let mut slow = Command::new("/bin/sh");
    slow.current_dir(&system.root)
        .args(["-c", "sleep 1; echo done; : > finished"]);
    let answer = run_to_its_end(&mut slow, "tool", limit, None);
    assert!(matches!(answer, Err(OwnerError::TooSlow { .. })));
    assert!(started.elapsed() < Duration::from_secs(1));
    wait_until(|| system.root.join("finished").exists());
}

#[test]
fn after_the_time_limit_a_command_is_still_named_and_its_output_stays_small() {
    let system = MadeUpSystem::new();
    let mut slow = Command::new("/bin/sh");
    slow.current_dir(&system.root).args([
        "-c",
        "echo $$ > number
        while [ ! -e write ]; do sleep 0.01; done
        head -c 60000000 /dev/zero; : > written
        while [ ! -e end ]; do sleep 0.01; done",
    ]);
    let limit = Duration::from_millis(300);
    let at_work = AtWork::note("a slow tool".into());
    let answer = run_to_its_end(&mut slow, "tool", limit, Some(at_work));
    assert!(matches!(answer, Err(OwnerError::TooSlow { .. })));
    let output = format!("/proc/{}/fd/1", system.read("number").trim());
    fs::write(system.root.join("write"), "").unwrap();
    wait_until(|| system.root.join("written").exists());
    wait_until(|| fs::metadata(&output).unwrap().len() < 20_000_000);
    let is_named = || list_commands_at_work().contains(&"a slow tool".into());
    assert!(is_named());
    fs::write(system.root.join("end"), "").unwrap();
    wait_until(|| !is_named());
}

fn wait_until(has_come: impl Fn() -> bool) {
    let started = Instant::now();
    while !has_come() {
        assert!(started.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_program_left_behind_does_not_delay_the_end() {
    let started = Instant::now();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "echo done; sleep 20 & exit 0"]);
    let limit = Duration::from_secs(60);
    assert!(run_to_its_end(&mut command, "tool", limit, None).is_ok());
    assert!(started.elapsed() < Duration::from_secs(15));
}

#[test]
fn a_program_that_writes_without_end_keeps_little_in_memory() {
    let system =
        prepare_uv("i=0; while [ $i -lt 20000 ]; do echo \"line $i\"; i=$((i+1)); done; exit 3");
    let target = system.offer_only(OwnerCommand::UvCacheClean);
    let error = run(&system.tools(), &target).unwrap_err().to_string();
    assert!(error.ends_with("line 19998 / line 19999"), "{error}");
}
