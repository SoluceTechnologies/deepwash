use std::io::{self, BufRead, BufReader, PipeWriter};
use std::process::{Child, Command, Output, Stdio};

use crate::support::{MadeUpHome, is_there};

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts the program with an output that it closes itself"
)]
fn start(home: &MadeUpHome, arguments: &[&str], output: PipeWriter) -> Child {
    Command::new(env!("CARGO_BIN_EXE_deepwash"))
        .args(arguments)
        .envs(home.list_variables())
        .env_remove("SUDO_UID")
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn run_with_closed_output(home: &MadeUpHome, arguments: &[&str]) -> Output {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    start(home, arguments, writer).wait_with_output().unwrap()
}

#[test]
fn a_closed_pipe_ends_quietly() {
    let home = MadeUpHome::new();
    home.create_project("app");
    for arguments in [
        &["purge"][..],
        &["purge", "--json"],
        &["history"],
        &["config"],
        &["completion", "bash"],
        &["--help"],
        &[],
    ] {
        let output = run_with_closed_output(&home, arguments);
        let messages = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{arguments:?} {messages}");
        assert!(messages.is_empty(), "{arguments:?} {messages}");
    }
}

#[test]
fn nothing_is_removed_when_the_preview_cannot_be_shown() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let output = run_with_closed_output(&home, &["purge", "--apply"]);
    let messages = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{messages}");
    assert!(messages.contains("Nothing was removed"), "{messages}");
    assert!(is_there(&target));
}

#[test]
fn a_pipe_closed_after_the_preview_does_not_stop_the_removal_halfway() {
    let home = MadeUpHome::new();
    let targets: Vec<_> = (0..40)
        .map(|index| home.create_project(format!("app-{index}")))
        .collect();
    let (reader, writer) = io::pipe().unwrap();
    let running = start(&home, &["purge", "--apply"], writer);
    let mut lines = BufReader::new(reader).lines();
    assert!(lines.any(|line| line.unwrap().starts_with("Selected: 40 items")));
    drop(lines);
    let output = running.wait_with_output().unwrap();
    let messages = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{messages}");
    assert!(messages.is_empty(), "{messages}");
    assert!(targets.iter().all(|target| !is_there(target)));
    let history = home.run(&["history"]).results;
    assert!(history.contains("removed 40 items"), "{history}");
}
