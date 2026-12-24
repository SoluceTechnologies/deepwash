use std::io::Write;
use std::process::{Command, Stdio};

use crate::support::{MadeUpHome, is_there, report_not_run};

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program inside a terminal made by another one"
)]
fn run_in_terminal(home: &MadeUpHome, command: &str, typed: &str) -> Option<(i32, String)> {
    let mut terminal = Command::new("script")
        .args(["-qec", command, "/dev/null"])
        .envs(home.list_variables())
        .env("DEEPWASH", env!("CARGO_BIN_EXE_deepwash"))
        .env("SHELL", "/bin/sh")
        .env("TERM", "xterm")
        .env_remove("NO_COLOR")
        .env_remove("SUDO_UID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut keyboard = terminal.stdin.take().unwrap();
    keyboard.write_all(typed.as_bytes()).unwrap();
    let output = terminal.wait_with_output().unwrap();
    let screen = String::from_utf8_lossy(&output.stdout).into_owned();
    Some((output.status.code().unwrap(), screen))
}

#[test]
fn a_terminal_asks_before_removing_and_shows_colours() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let apply = "\"$DEEPWASH\" purge --apply";
    let Some((code, screen)) = run_in_terminal(&home, apply, "\n") else {
        report_not_run("the program 'script' is not installed");
        return;
    };
    assert_eq!(code, 0, "{screen}");
    assert!(screen.contains("[y/N]"), "{screen}");
    assert!(screen.contains("\x1b[32m[x]"), "{screen}");
    assert!(is_there(&target));

    let plain = format!("{apply} --no-color");
    let (_, screen) = run_in_terminal(&home, &plain, "n\n").unwrap();
    assert!(!screen.contains('\x1b') && screen.contains("[x]"));
    let refused = format!("NO_COLOR=1 {apply}");
    let (_, screen) = run_in_terminal(&home, &refused, "n\n").unwrap();
    assert!(!screen.contains('\x1b') && screen.contains("[x]"));
    assert!(is_there(&target));

    let (code, screen) = run_in_terminal(&home, apply, "y\n").unwrap();
    assert_eq!(code, 0, "{screen}");
    assert!(!is_there(&target));
}
