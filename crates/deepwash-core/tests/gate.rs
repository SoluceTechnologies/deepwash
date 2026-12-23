use std::env;
use std::ffi::OsStr;
use std::fs;
use std::process::{Command, Output};
use std::sync::Arc;

use deepwash_core::config::Loaded;
use deepwash_core::platform::{Dirs, Mounts};
use deepwash_core::safety::Gate;
use tempfile::TempDir;

const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

#[test]
fn a_gate_opens_in_this_environment() {
    let folder = TempDir::new().unwrap();
    let home = folder.path().join("home");
    fs::create_dir(&home).unwrap();
    let dirs = Dirs {
        config: home.join("config"),
        state: home.join("state"),
        cache: home.join("cache"),
        home,
    };
    let mounts = Arc::new(Mounts::load().unwrap());
    if let Err(error) = Gate::new(&dirs, &Loaded::default(), mounts) {
        panic!("{error}");
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs itself again, because it may not change its own environment"
)]
fn open_gate_in_another_process(sandbox: &OsStr) -> Output {
    Command::new(env::current_exe().unwrap())
        .args(["--exact", "a_gate_opens_in_this_environment"])
        .env(SANDBOX_VARIABLE, sandbox)
        .output()
        .unwrap()
}

#[test]
fn every_program_obeys_the_sandbox_variable() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    assert!(
        open_gate_in_another_process(sandbox.path().as_os_str())
            .status
            .success()
    );
    for unusable in [OsStr::new(""), OsStr::new("relative"), missing.as_os_str()] {
        let output = open_gate_in_another_process(unusable);
        assert!(!output.status.success(), "{}", unusable.display());
        assert!(String::from_utf8_lossy(&output.stdout).contains(SANDBOX_VARIABLE));
    }
}
