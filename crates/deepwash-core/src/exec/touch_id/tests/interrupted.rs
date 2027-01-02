use std::fs;

use super::fixtures::{INSTALL, MOVE, Mac, SUDO, list_names};
use crate::exec::TouchIdError;
use crate::exec::touch_id::policy::OWN_LINE;

const MINE: &str = "auth optional pam_reattach.so\n";
const ONLY_ONCE: &str = "[ -e failed ] && exec /bin/mv \"$@\"\n: > failed\n";

fn make_mac(name: &str, script: &str) -> Mac {
    let mac = Mac::new();
    mac.write("sudo_local", MINE);
    mac.add_program(name, script);
    mac
}

fn check_nothing_changed(mac: &Mac) {
    let refused = mac.switch(true).unwrap_err();
    assert!(
        matches!(refused, TouchIdError::NothingChanged { .. }),
        "{refused}"
    );
    assert_eq!(mac.read().as_deref(), Some(MINE), "{refused}");
    assert_eq!(list_names(&mac.dirs.state), [""; 0]);
}

#[test]
fn a_prepared_file_that_is_not_what_was_written_never_takes_the_place() {
    for spoil in [
        "echo 'auth suffi' >> \"$9\"",
        "/bin/cp /dev/null \"$9\"",
        "/bin/rm -f \"$9\"",
        "/bin/chmod 0666 \"$9\"",
        "/bin/rm -f \"$9\"; /bin/ln -s \"$8\" \"$9\"",
        "exit 1",
    ] {
        let mac = make_mac(
            "install",
            &format!("{INSTALL}\n/bin/chmod 0644 \"$9\"\n{spoil}"),
        );
        check_nothing_changed(&mac);
        assert_eq!(
            mac.list_policies(),
            ["sudo", "sudo_local", "sudo_local.template"],
            "{spoil}"
        );
    }
}

#[test]
fn a_move_that_fails_leaves_the_file_as_it_was() {
    let mac = make_mac("mv", "exit 1");
    check_nothing_changed(&mac);
    assert_eq!(
        mac.list_policies(),
        ["sudo", "sudo_local", "sudo_local.template"]
    );
}

#[test]
fn a_file_that_cannot_be_read_back_is_taken_back_at_once() {
    for spoil in [
        "/bin/mv \"$@\"; /bin/chmod 0644 \"$3\"; echo 'auth suffi' >> \"$3\"",
        "/bin/mv \"$@\"; /bin/chmod 0000 \"$3\"",
        "/bin/rm \"$3\"",
        "/bin/mv \"$@\"; exit 1",
    ] {
        let mac = make_mac("mv", &format!("{ONLY_ONCE}{spoil}"));
        let refused = mac.switch(true).unwrap_err();
        assert!(
            matches!(refused, TouchIdError::TakenBack { .. }),
            "{refused}"
        );
        assert_eq!(mac.read().as_deref(), Some(MINE), "{spoil}");
    }
}

#[test]
fn a_sudo_that_fails_only_once_after_the_change_takes_it_back() {
    let fails_once = format!(
        "if /bin/grep -q pam_tid etc/pam.d/sudo_local && [ ! -e failed ]; then : > failed; exit 1; fi\n{SUDO}"
    );
    let mac = make_mac("sudo", &fails_once);
    let refused = mac.switch(true).unwrap_err();
    assert!(
        matches!(refused, TouchIdError::TakenBack { .. }),
        "{refused}"
    );
    assert_eq!(mac.read().as_deref(), Some(MINE));
}

#[test]
fn a_sudo_that_is_broken_by_the_change_is_told_with_the_way_out() {
    let mac = make_mac("mv", &format!(": > sudo.broken\n{MOVE}"));
    let refused = mac.switch(true).unwrap_err();
    assert!(
        matches!(refused, TouchIdError::NotTakenBack { .. }),
        "{refused}"
    );
    let text = refused.to_string();
    for needed in [
        "Keep this terminal open",
        "osascript",
        "unable to initialize PAM",
    ] {
        assert!(text.contains(needed), "{text}");
    }
}

#[test]
fn what_an_interrupted_run_left_does_not_disturb_the_next_one() {
    let mac = make_mac("mv", MOVE);
    mac.write("sudo_local.deepwash", "auth suffi");
    fs::create_dir_all(&mac.dirs.state).unwrap();
    fs::write(mac.dirs.state.join("sudo_local.new"), "auth suffi").unwrap();
    mac.switch(true).unwrap();
    assert_eq!(mac.read(), Some(format!("{MINE}{OWN_LINE}\n")));
    assert_eq!(
        mac.list_policies(),
        ["sudo", "sudo_local", "sudo_local.template"]
    );
}

#[test]
fn without_the_right_nothing_is_written() {
    let mac = make_mac("sudo", "echo 'sudo: a password is required' >&2; exit 1");
    check_nothing_changed(&mac);
    assert!(!mac.dirs.state.exists());
}
