use std::env;
use std::ffi::OsStr;
use std::fs;
use std::process::{Command, Output};
use std::sync::Arc;

use deepwash_core::config::load;
use deepwash_core::platform::{Dirs, Mounts};
use deepwash_core::safety::Gate;
use tempfile::TempDir;

const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

#[test]
fn a_broken_config_gives_no_gate() {
    let folder = TempDir::new().unwrap();
    let dirs = Dirs {
        home: folder.path().join("home"),
        config: folder.path().join("config"),
        state: folder.path().join("state"),
        cache: folder.path().join("cache"),
    };
    fs::create_dir(&dirs.config).unwrap();
    fs::write(dirs.config.join("config.toml"), "keep = [").unwrap();
    let mounts = Arc::new(Mounts::load().unwrap());
    match Gate::new(&dirs, &load(&dirs), mounts) {
        Ok(_) => panic!("the gate opened"),
        Err(error) => println!("{error}"),
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs itself again, because it may not change its own environment"
)]
fn open_gate_in_another_process(sandbox: &OsStr) -> Output {
    Command::new(env::current_exe().unwrap())
        .args(["--nocapture", "--exact", "a_broken_config_gives_no_gate"])
        .env(SANDBOX_VARIABLE, sandbox)
        .output()
        .unwrap()
}

#[test]
fn every_program_obeys_the_sandbox_variable() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    let read_problem = |folder: &OsStr| {
        let output = open_gate_in_another_process(folder);
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let problem = read_problem(sandbox.path().as_os_str());
    assert!(problem.contains("keep list"), "{problem}");
    for unusable in [OsStr::new(""), OsStr::new("relative"), missing.as_os_str()] {
        let problem = read_problem(unusable);
        assert!(problem.contains(SANDBOX_VARIABLE), "{problem}");
    }
}
