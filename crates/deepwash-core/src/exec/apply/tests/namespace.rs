use std::env;
use std::path::Path;
use std::process::Command;

use crate::safety::tests::fixtures::report_not_run;

const INSIDE_NAMESPACE: &str = "DEEPWASH_TEST_MAY_MOUNT";
const START_IN_NAMESPACE: [&str; 3] = ["--user", "--map-root-user", "--mount"];

pub fn may_mount(module: &str, test_name: &str) -> bool {
    if env::var_os(INSIDE_NAMESPACE).is_some() {
        return true;
    }
    let start = |program: &Path, arguments: &[&str]| {
        Command::new("unshare")
            .args(START_IN_NAMESPACE)
            .arg(program)
            .args(arguments)
            .env(INSIDE_NAMESPACE, "1")
            .output()
    };
    let can_mount = start(Path::new("mount"), &["--bind", "/tmp", "/tmp"])
        .is_ok_and(|output| output.status.success());
    if !can_mount {
        report_not_run("this system does not let a user namespace mount a folder");
        return false;
    }
    let full_name = format!("{}::{test_name}", module.split_once("::").unwrap().1);
    let output = start(
        &env::current_exe().unwrap(),
        &["--exact", "--nocapture", &full_name],
    )
    .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

pub fn mount(source: &Path, place: &Path) {
    let status = Command::new("mount")
        .arg("--bind")
        .args([source, place])
        .status()
        .unwrap();
    assert!(status.success());
}

pub fn unmount(place: &Path) {
    let status = Command::new("umount").arg(place).status().unwrap();
    assert!(status.success());
}
