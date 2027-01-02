use std::process::Command;

use crate::elevated::read_reason;
use crate::support::{MadeUpHome, PROGRAM, Ran, SANDBOX, is_there, report_not_run};

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program as the administrator of its own user namespace"
)]
fn run_as_root(home: &MadeUpHome, rule: &str, closing_variables: &[&str]) -> Option<Ran> {
    let mut command = home.isolate(Command::new("unshare"));
    for name in [SANDBOX, "DEEPWASH_NO_OWNER_PROGRAMS"] {
        if !closing_variables.contains(&name) {
            command.env_remove(name);
        }
    }
    let output = command
        .args(["--user", "--map-root-user", PROGRAM])
        .args(["elevated", rule, "--expect", "1-2-3-4"])
        .output();
    let output = output.ok().filter(|output| !output.stdout.is_empty());
    if output.is_none() {
        report_not_run("this system does not let a user namespace start");
    }
    output.map(|output| Ran {
        code: output.status.code().unwrap(),
        results: String::from_utf8(output.stdout).unwrap(),
        messages: String::from_utf8(output.stderr).unwrap(),
    })
}

#[test]
fn as_root_it_accepts_no_path_and_no_rule_of_another_kind() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    for rule in [
        cache.to_str().unwrap(),
        "apt-clean",
        "npm-cache",
        "windows-temp",
        "system-caches",
        "",
    ] {
        let Some(ran) = run_as_root(&home, rule, &[]) else {
            return;
        };
        assert_eq!(ran.code, 3, "{ran:?}");
        let reason = read_reason(&ran);
        let expected = format!(
            "'{rule}' names nothing that Deepwash cleans as the administrator on this system"
        );
        assert_eq!(reason, expected);
    }
    assert!(is_there(&cache) && !is_there(&home.locate_dirs().state));
}

#[test]
fn a_variable_that_keeps_deepwash_out_of_the_system_keeps_root_out_too() {
    let home = MadeUpHome::new();
    for variable in [SANDBOX, "DEEPWASH_NO_OWNER_PROGRAMS"] {
        let Some(ran) = run_as_root(&home, "system-caches", &[variable]) else {
            return;
        };
        let reason = read_reason(&ran);
        assert!(
            reason.contains("so nothing of the system is touched"),
            "{reason}"
        );
    }
}
