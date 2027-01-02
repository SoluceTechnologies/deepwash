use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::process::{self, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::run::{Limits, run_within};
use crate::exec::probe::{ProbeError, Program};
use crate::model::CancelToken;

const ROLE: &str = "DEEPWASH_TEST_PROGRAM";
const HEARTBEATS: &str = "DEEPWASH_TEST_HEARTBEATS";
const BETWEEN_HEARTBEATS: Duration = Duration::from_millis(10);
const ONE_MEGABYTE: u64 = 1_000_000;
const SHORT: Duration = Duration::from_millis(300);

#[test]
fn plays_the_program_that_the_other_tests_start() {
    match env::var(ROLE).as_deref() {
        Ok("sleeper") => thread::sleep(LONG_ENOUGH),
        Ok("flooder") => flood_the_output(),
        Ok("parent") => {
            let mut child = play("child").stdout(Stdio::null()).spawn().unwrap();
            while !fs::exists(env::var_os(HEARTBEATS).unwrap()).unwrap() {
                thread::sleep(BETWEEN_HEARTBEATS);
            }
            flood_the_output();
            child.wait().unwrap();
        }
        Ok("child") => {
            let mut heartbeats = File::create(env::var_os(HEARTBEATS).unwrap()).unwrap();
            let gives_up = Instant::now() + 2 * LONG_ENOUGH;
            while Instant::now() < gives_up {
                heartbeats.write_all(b"x").unwrap();
                thread::sleep(BETWEEN_HEARTBEATS);
            }
        }
        Ok("reader") => {
            let mut input = Vec::new();
            io::stdin().read_to_end(&mut input).unwrap();
            println!("read {} bytes", input.len());
        }
        Ok("failure") => {
            io::stderr().write_all(&vec![b'e'; 200_000]).unwrap();
            process::exit(3);
        }
        Ok("partial answer") => {
            println!("one of two");
            process::exit(1);
        }
        Ok("polite failure") => {
            eprintln!("bad\u{1b}[31m news");
            process::exit(4);
        }
        _ => {}
    }
}

fn flood_the_output() {
    while io::stdout().write_all(&[b'x'; 1000]).is_ok() {}
}

fn play(role: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--nocapture", "--exact"])
        .arg("exec::probe::tests::limits::plays_the_program_that_the_other_tests_start")
        .env(ROLE, role);
    command
}

fn start(role: &str, time: Duration) -> Result<String, ProbeError> {
    start_with_input(role, time, Vec::new())
}

fn start_with_input(role: &str, time: Duration, input: Vec<u8>) -> Result<String, ProbeError> {
    let limits = Limits {
        answers_with_messages: false,
        time,
        output_bytes: ONE_MEGABYTE,
        accepts_code: &|_| false,
    };
    run_within(
        Program::Git,
        play(role),
        input,
        &limits,
        &CancelToken::new(),
    )
    .map(|output| String::from_utf8_lossy(&output).into_owned())
}

#[test]
fn an_accepted_code_keeps_what_was_written() {
    let limits = Limits {
        answers_with_messages: false,
        time: LONG_ENOUGH,
        output_bytes: ONE_MEGABYTE,
        accepts_code: &|code| code == 1,
    };
    let run = |role| {
        let cancel = CancelToken::new();
        run_within(Program::Git, play(role), Vec::new(), &limits, &cancel)
    };
    let output = String::from_utf8(run("partial answer").unwrap()).unwrap();
    assert!(output.contains("one of two"), "{output}");
    let other_code = run("polite failure").unwrap_err();
    assert!(matches!(
        other_code,
        ProbeError::Failed { code: Some(4), .. }
    ));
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
        answers_with_messages: false,
        time: SHORT,
        output_bytes: ONE_MEGABYTE,
        accepts_code: &|_| false,
    };
    assert_is_too_slow(
        &run_within(
            Program::Git,
            command,
            Vec::new(),
            &limits,
            &CancelToken::new(),
        )
        .unwrap_err(),
    );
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
fn a_program_receives_the_whole_input() {
    let output = start_with_input("reader", LONG_ENOUGH, vec![b'a'; 3_000_000]).unwrap();
    assert!(output.contains("read 3000000 bytes"), "{output}");
}

#[test]
fn an_input_that_nobody_reads_does_not_delay_the_time_limit() {
    let started = Instant::now();
    let input = vec![b'a'; 3_000_000];
    assert_is_too_slow(&start_with_input("sleeper", SHORT, input).unwrap_err());
    assert!(started.elapsed() < LONG_ENOUGH / 2);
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
        answers_with_messages: false,
        time: LONG_ENOUGH,
        output_bytes: ONE_MEGABYTE,
        accepts_code: &|_| false,
    };
    let missing = Command::new(env::temp_dir().join("deepwash-no-such-program"));
    let error = run_within(
        Program::Git,
        missing,
        Vec::new(),
        &limits,
        &CancelToken::new(),
    )
    .unwrap_err();
    assert!(matches!(error, ProbeError::Failed { code: None, .. }));
}

#[test]
fn processes_started_by_a_stopped_program_are_stopped_too() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let heartbeats = sandbox.path().join("heartbeats");
    let mut command = play("parent");
    command.env(HEARTBEATS, &heartbeats);
    let limits = Limits {
        answers_with_messages: false,
        time: LONG_ENOUGH,
        output_bytes: ONE_MEGABYTE,
        accepts_code: &|_| false,
    };
    let error = run_within(
        Program::Git,
        command,
        Vec::new(),
        &limits,
        &CancelToken::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, ProbeError::OutputTooLarge { .. }),
        "{error}"
    );

    let count_heartbeats = || fs::metadata(&heartbeats).unwrap().len();
    let gives_up = Instant::now() + LONG_ENOUGH;
    loop {
        let counted = count_heartbeats();
        thread::sleep(20 * BETWEEN_HEARTBEATS);
        if count_heartbeats() == counted {
            return;
        }
        assert!(Instant::now() < gives_up, "the child is still running");
    }
}
