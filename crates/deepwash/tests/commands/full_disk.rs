use std::os::unix::fs::MetadataExt;
use std::process::{Command, Output};

use crate::support::{MadeUpHome, is_there, report_not_run};

const MOUNT_THEN_RUN: &str = "mount -t tmpfs -o size=4k,nr_inodes=1 tmpfs \"$XDG_STATE_HOME\" \
    && exec unshare --user --map-user=\"$USER_ID\" --map-group=\"$GROUP_ID\" \"$@\"";

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs the program where its own folder is on a full disk"
)]
fn run_on_a_full_disk(home: &MadeUpHome, program: &[&str]) -> Option<Output> {
    let user = std::fs::metadata("/proc/self").unwrap();
    let output = Command::new("unshare")
        .args(["--user", "--map-root-user", "--mount"])
        .args(["sh", "-c", MOUNT_THEN_RUN, "sh"])
        .args(program)
        .envs(home.list_variables())
        .env("USER_ID", user.uid().to_string())
        .env("GROUP_ID", user.gid().to_string())
        .env_remove("SUDO_UID")
        .output();
    output.ok()
}

#[test]
fn a_full_disk_can_still_be_cleaned_without_a_journal() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    std::fs::create_dir_all(home.locate(&[".own", "state"])).unwrap();
    let can_run = run_on_a_full_disk(&home, &["true"]).is_some_and(|ran| ran.status.success());
    if !can_run {
        report_not_run("this system does not let a user namespace mount a folder");
        return;
    }
    let purge = |more: &[&str]| {
        let program = [env!("CARGO_BIN_EXE_deepwash"), "purge", "--apply"];
        let output = run_on_a_full_disk(&home, &[&program, more].concat()).unwrap();
        let messages = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), messages)
    };
    let (code, messages) = purge(&[]);
    assert_eq!(code, Some(3), "{messages}");
    assert!(messages.contains("--no-journal"), "{messages}");
    assert!(is_there(&target));
    let (code, messages) = purge(&["--no-journal"]);
    assert_eq!(code, Some(0), "{messages}");
    assert!(messages.contains("another run"), "{messages}");
    assert!(!is_there(&target));
}
