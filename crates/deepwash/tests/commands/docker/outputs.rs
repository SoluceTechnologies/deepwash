use std::io;
use std::process::{Command, Stdio};

use deepwash_fake_engine::Stock;

use super::support::list_changes;
use crate::support::MadeUpHome;

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts the program with an output that is already closed"
)]
fn run_with_closed_output(home: &MadeUpHome, arguments: &[&str]) -> (Option<i32>, String) {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_deepwash"))
        .arg("docker")
        .args(arguments)
        .envs(home.list_variables())
        .env_remove("DEEPWASH_SANDBOX")
        .env_remove("SUDO_UID")
        .stdin(Stdio::null())
        .stdout(writer)
        .output()
        .unwrap();
    let messages = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), messages)
}

#[test]
fn a_closed_output_ends_a_preview_quietly_and_refuses_a_removal() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let quiet = run_with_closed_output(&home, &["--host", &engine.host]);
    assert_eq!(quiet, (Some(0), String::new()));
    let removing = ["--host", &engine.host, "--apply", "--yes"];
    let (code, messages) = run_with_closed_output(&home, &removing);
    assert_eq!(code, Some(3), "{messages}");
    assert!(messages.contains("cannot be shown"), "{messages}");
    assert_eq!(list_changes(&engine), [""; 0]);
}
