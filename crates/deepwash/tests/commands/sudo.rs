use std::process::Command;

use deepwash_fake_engine::Stock;

use crate::support::{MadeUpHome, is_there, report_not_run};

fn run_with_sudo(home: &MadeUpHome, program: &str, arguments: &[&str]) -> (i32, String) {
    run_as_administrator(home, program, arguments, Some("1000"))
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program as the administrator of its own user namespace"
)]
fn run_as_administrator(
    home: &MadeUpHome,
    program: &str,
    arguments: &[&str],
    sudo_user: Option<&str>,
) -> (i32, String) {
    let output = Command::new("unshare")
        .args(["--user", "--map-root-user", program])
        .args(arguments)
        .envs(home.list_variables())
        .env_remove("SUDO_UID")
        .envs(sudo_user.map(|user| ("SUDO_UID", user)))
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
    if run_with_sudo(&home, "true", &[]).0 != 0 {
        report_not_run("this system does not let a user namespace start");
        return;
    }
    let program = env!("CARGO_BIN_EXE_deepwash");
    for arguments in [&["purge"][..], &["purge", "--apply"]] {
        let (code, messages) = run_with_sudo(&home, program, arguments);
        assert_eq!(code, 3, "{messages}");
        assert!(messages.contains("without sudo"), "{messages}");
    }
    assert!(is_there(&target));
    assert_eq!(run_with_sudo(&home, program, &["history"]).0, 0);
}

#[test]
fn a_root_login_is_warned_and_docker_with_sudo_is_not() {
    let home = MadeUpHome::new();
    if run_with_sudo(&home, "true", &[]).0 != 0 {
        report_not_run("this system does not let a user namespace start");
        return;
    }
    let program = env!("CARGO_BIN_EXE_deepwash");
    let engine = Stock::usual().serve();
    let docker = ["docker", "--host", &engine.host];
    let warning = "this is the administrator account";
    for (arguments, sudo_user, is_warned) in [
        (&docker[..], None, true),
        (&docker, Some("1000"), false),
        (&["purge"], None, true),
    ] {
        let (code, messages) = run_as_administrator(&home, program, arguments, sudo_user);
        assert_eq!(code, 0, "{messages}");
        assert_eq!(messages.contains(warning), is_warned, "{messages}");
    }
}

#[test]
fn the_overview_with_sudo_leaves_the_projects_out_and_writes_nothing() {
    let home = MadeUpHome::new();
    home.create_project("app");
    if run_with_sudo(&home, "true", &[]).0 != 0 {
        report_not_run("this system does not let a user namespace start");
        return;
    }
    let (code, messages) = run_with_sudo(&home, env!("CARGO_BIN_EXE_deepwash"), &["--json"]);
    assert_eq!(code, 3, "{messages}");
    assert!(messages.contains("'purge' does not run with sudo"));
    assert!(!is_there(&home.locate_dirs().cache));
}
