#![cfg(target_os = "macos")]

mod throwaway;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

use assert_cmd::cargo::cargo_bin_cmd;
use throwaway::find_password;

const LAST_LINE: &str = "THE REAL TOOL WAS CHECKED TO THE END";
const POLICY: &str = "/etc/pam.d/sudo_local";
const ACTIVE_PART: &str = "auth       sufficient     pam_tid.so ";
const READ_ONLY_FOR_ALL: u32 = 0o444;

#[test]
fn sudo_still_works_after_each_change_of_the_real_file() {
    let Some(password) = find_password() else {
        return;
    };
    assert!(!Path::new(POLICY).exists(), "{POLICY} is there already");
    check_sudo(&password);

    assert!(run(&["enable"]).contains("Nothing was changed"));
    assert!(!Path::new(POLICY).exists(), "the preview wrote {POLICY}");

    run(&["enable", "--apply", "--yes"]);
    check_sudo(&password);
    let on = fs::read_to_string(POLICY).unwrap();
    assert!(on.starts_with(ACTIVE_PART), "{on}");
    check_rights();
    assert!(run(&["status"]).contains("sudo: on, written by Deepwash"));
    run(&["enable", "--apply", "--yes"]);
    assert_eq!(fs::read_to_string(POLICY).unwrap(), on);

    run(&["disable", "--apply", "--yes"]);
    check_sudo(&password);
    assert_eq!(fs::read_to_string(POLICY).unwrap(), "");
    check_rights();
    let prepared = format!("{POLICY}.deepwash");
    assert!(!Path::new(&prepared).exists(), "{prepared} was left behind");
    println!("\n{LAST_LINE}");
}

fn run(arguments: &[&str]) -> String {
    println!("$ deepwash touchid {}", arguments.join(" "));
    let output = cargo_bin_cmd!("deepwash")
        .arg("touchid")
        .args(arguments)
        .env_remove("DEEPWASH_SANDBOX")
        .env_remove("SUDO_UID")
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    println!("{text}{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{arguments:?}");
    text
}

fn check_rights() {
    let found = fs::symlink_metadata(POLICY).unwrap();
    assert!(found.is_file());
    assert_eq!((found.uid(), found.gid()), (0, 0));
    assert_eq!(found.mode() & 0o7777, READ_ONLY_FOR_ALL);
}

fn check_sudo(password: &str) {
    run_sudo(&["-k"]);
    run_sudo(&["-n", "true"]);
    let with_a_password = "printf '%s\\n' \"$1\" | sudo -k -S true";
    run_sudo(&[
        "-n",
        "-u",
        "throwaway",
        "/bin/sh",
        "-c",
        with_a_password,
        "sh",
        password,
    ]);
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test asks the sudo of a throwaway machine whether it still works"
)]
fn run_sudo(arguments: &[&str]) {
    let output = Command::new("/usr/bin/sudo")
        .args(arguments)
        .current_dir("/")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
