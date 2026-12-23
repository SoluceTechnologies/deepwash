use std::env;
use std::io::{self, Read, Write};
use std::process::{self, Command};
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::run::{Limits, run_within};
use crate::exec::probe::{ProbeError, Program};

const ROLE: &str = "DEEPWASH_TEST_PROGRAM";
const ONE_MEGABYTE: u64 = 1_000_000;
const SHORT: Duration = Duration::from_millis(300);

#[test]
fn plays_the_program_that_the_other_tests_start() {
    match env::var(ROLE).as_deref() {
        Ok("sleeper") => thread::sleep(LONG_ENOUGH),
        Ok("flooder") => while io::stdout().write_all(&[b'x'; 1000]).is_ok() {},
        Ok("reader") => {
            let mut input = Vec::new();
            io::stdin().read_to_end(&mut input).unwrap();
            println!("read {} bytes", input.len());
        }
        Ok("failure") => {
            io::stderr().write_all(&vec![b'e'; 200_000]).unwrap();
            process::exit(3);
        }
        Ok("polite failure") => {
            eprintln!("bad\u{1b}[31m news");
            process::exit(4);
        }
        _ => {}
    }
}

fn start(role: &str, time: Duration) -> Result<String, ProbeError> {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--nocapture", "--exact"])
        .arg("exec::probe::tests::limits::plays_the_program_that_the_other_tests_start")
        .env(ROLE, role);
    let limits = Limits {
        time,
        output_bytes: ONE_MEGABYTE,
    };
    run_within(Program::Git, command, &limits)
        .map(|output| String::from_utf8_lossy(&output).into_owned())
}

#[test]
fn probe_times_out() {
    let started = Instant::now();
    assert_is_too_slow(&start("sleeper", SHORT).unwrap_err());
    assert!(started.elapsed() < LONG_ENOUGH / 2);
}

fn assert_is_too_slow(error: &ProbeError) {
    assert!(
        matches!(error, ProbeError::TooSlow { limit, .. } if *limit == SHORT),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn a_program_that_closes_its_output_and_goes_on_is_stopped() {
    let started = Instant::now();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "exec >&- 2>&-; sleep 60"]);
    let limits = Limits {
        time: SHORT,
        output_bytes: ONE_MEGABYTE,
    };
    assert_is_too_slow(&run_within(Program::Git, command, &limits).unwrap_err());
    assert!(started.elapsed() < LONG_ENOUGH / 2);
}

#[test]
fn a_program_that_never_stops_writing_is_stopped() {
    let started = Instant::now();
    let error = start("flooder", LONG_ENOUGH).unwrap_err();
    assert!(matches!(
        error,
        ProbeError::OutputTooLarge {
            limit: ONE_MEGABYTE,
            ..
        }
    ));
    assert!(started.elapsed() < LONG_ENOUGH);
}

#[test]
fn a_program_finds_its_input_closed() {
    let output = start("reader", LONG_ENOUGH).unwrap();
    assert!(output.contains("read 0 bytes"), "{output}");
}

#[test]
fn a_failure_gives_its_code_and_a_message_that_is_safe_to_show() {
    let error = start("polite failure", LONG_ENOUGH).unwrap_err();
    let ProbeError::Failed { code, message, .. } = &error else {
        panic!("{error}");
    };
    assert_eq!(*code, Some(4));
    assert_eq!(message, "bad\u{fffd}[31m news");
    assert_eq!(
        error.to_string(),
        "git failed with code 4: bad\u{fffd}[31m news"
    );
}

#[test]
fn a_long_error_message_is_cut_and_does_not_block_the_program() {
    let error = start("failure", LONG_ENOUGH).unwrap_err();
    let ProbeError::Failed { code, message, .. } = error else {
        panic!("{error}");
    };
    assert_eq!(code, Some(3));
    assert!(message.len() < 10_000);
    assert!(message.starts_with("eee"));
}

#[test]
fn a_program_that_cannot_be_started_is_a_failure_without_a_code() {
    let limits = Limits {
        time: LONG_ENOUGH,
        output_bytes: ONE_MEGABYTE,
    };
    let missing = Command::new(env::temp_dir().join("deepwash-no-such-program"));
    let error = run_within(Program::Git, missing, &limits).unwrap_err();
    assert!(matches!(error, ProbeError::Failed { code: None, .. }));
}

#[cfg(unix)]
#[test]
fn processes_started_by_a_stopped_program_are_stopped_too() {
    use rustix::process::{Pid, test_kill_process};

    let sandbox = tempfile::TempDir::new().unwrap();
    let identifier_file = sandbox.path().join("identifier");
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "sleep 60 & echo $! > \"$1\"; wait", "sh"])
        .arg(&identifier_file);
    let limits = Limits {
        time: Duration::from_secs(1),
        output_bytes: ONE_MEGABYTE,
    };
    let error = run_within(Program::Git, command, &limits).unwrap_err();
    assert!(matches!(error, ProbeError::TooSlow { .. }));

    let identifier = std::fs::read_to_string(&identifier_file).unwrap();
    let sleeper = Pid::from_raw(identifier.trim().parse().unwrap()).unwrap();
    let gives_up = Instant::now() + LONG_ENOUGH;
    while test_kill_process(sleeper).is_ok() {
        assert!(Instant::now() < gives_up, "the child is still running");
        thread::sleep(Duration::from_millis(10));
    }
}
