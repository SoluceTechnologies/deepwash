use std::env;
use std::ffi::OsStr;
use std::process::Command;

const INSIDE: &str = "DEEPWASH_TEST_INSIDE_CHILD";

pub fn run_in_child(test_name: &str, variables: &[(&str, &OsStr)], test: impl FnOnce()) {
    if env::var_os(INSIDE).is_some() {
        return test();
    }
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", test_name, "--nocapture"])
        .env(INSIDE, "1")
        .envs(variables.iter().copied())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let has_run = output.status.success() && text.contains("1 passed");
    assert!(has_run, "{text}{}", String::from_utf8_lossy(&output.stderr));
}
