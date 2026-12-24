use std::process::Command;

use crate::support::{MadeUpHome, is_there, report_not_run};

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program as the administrator of its own user namespace"
)]
fn run_as_administrator(home: &MadeUpHome, program: &str, arguments: &[&str]) -> (i32, String) {
    let output = Command::new("unshare")
        .args(["--user", "--map-root-user", program])
        .args(arguments)
        .envs(home.list_variables())
        .env("SUDO_UID", "1000")
        .output();
    output.map_or((-1, String::new()), |output| {
        let messages = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code().unwrap_or(-1), messages)
    })
}

#[test]
fn sudo_is_refused_for_purge_and_not_for_reading_the_history() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    if run_as_administrator(&home, "true", &[]).0 != 0 {
        report_not_run("this system does not let a user namespace start");
        return;
    }
    let program = env!("CARGO_BIN_EXE_deepwash");
    for arguments in [&["purge"][..], &["purge", "--apply"]] {
        let (code, messages) = run_as_administrator(&home, program, arguments);
        assert_eq!(code, 3, "{messages}");
        assert!(messages.contains("without sudo"), "{messages}");
    }
    assert!(is_there(&target));
    assert_eq!(run_as_administrator(&home, program, &["history"]).0, 0);
}
