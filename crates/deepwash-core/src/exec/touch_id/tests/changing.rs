use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::fixtures::{Mac, list_names};
use crate::exec::touch_id::policy::OWN_LINE;
use crate::exec::{TouchId, TouchIdError, change_touch_id, read_touch_id};

const MINE: &str = "auth optional pam_reattach.so\n# caf\u{e9}";

#[test]
fn it_goes_on_and_off_and_leaves_nothing_else_behind() {
    for before in [None, Some(MINE), Some("")] {
        let mac = Mac::new();
        if let Some(text) = before {
            mac.write("sudo_local", text);
        }
        let state = || read_touch_id(&mac.tools()).unwrap();
        assert_eq!(state(), TouchId::Off);

        mac.switch(true).unwrap();
        let on = mac.read().unwrap();
        assert!(on.contains(OWN_LINE) && on.starts_with(before.unwrap_or_default()));
        assert_eq!(state(), TouchId::On);

        mac.switch(false).unwrap();
        assert_eq!(mac.read().as_deref(), Some(before.unwrap_or_default()));
        assert_eq!(state(), TouchId::Off);
        assert_eq!(
            mac.list_policies(),
            ["sudo", "sudo_local", "sudo_local.template"]
        );
        assert_eq!(list_names(&mac.dirs.state), [""; 0]);
    }
}

#[test]
fn enabling_twice_changes_nothing() {
    let mac = Mac::new();
    mac.switch(true).unwrap();
    let once = mac.read();
    assert!(mac.plan(true).unwrap().is_none());
    mac.switch(true).unwrap();
    assert_eq!(mac.read(), once);
}

#[test]
fn the_preview_shows_the_exact_file() {
    let mac = Mac::new();
    mac.write("sudo_local", MINE);
    let change = mac.plan(true).unwrap().unwrap();
    assert_eq!(change.file, mac.locate("sudo_local"));
    assert_eq!(change.contents, format!("{MINE}\n{OWN_LINE}"));
    assert_eq!(mac.read().as_deref(), Some(MINE));
    assert!(!mac.has_asked_sudo());
    change_touch_id(&mac.tools(), &mac.dirs, &change).unwrap();
    assert_eq!(mac.read(), Some(change.contents));
    let asked = fs::read_to_string(mac.root.join("sudo.log")).unwrap();
    for command in change.commands {
        let without_sudo = command.trim_start_matches("sudo ");
        assert!(asked.contains(without_sudo), "{command} is not in {asked}");
    }
}

#[test]
fn disabling_leaves_a_file_of_somebody_else_alone() {
    let mac = Mac::new();
    let by_hand = "auth       sufficient     pam_tid.so\n";
    mac.write("sudo_local", by_hand);
    assert_eq!(read_touch_id(&mac.tools()).unwrap(), TouchId::OnByHand);
    assert!(mac.plan(true).unwrap().is_none());
    let refused = mac.switch(false).unwrap_err();
    assert!(matches!(refused, TouchIdError::NotOurs { .. }), "{refused}");
    assert_eq!(mac.read().as_deref(), Some(by_hand));
    assert!(!mac.has_asked_sudo());
}

#[test]
fn a_link_in_place_of_the_file_is_refused() {
    let mac = Mac::new();
    let target = mac.root.join("target");
    fs::write(&target, MINE).unwrap();
    fs::set_permissions(&target, Permissions::from_mode(0o644)).unwrap();
    let place = mac.locate("sudo_local");
    symlink(&target, &place).unwrap();
    check_it_is_refused(&mac);
    assert!(place.is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), MINE);

    fs::remove_file(&place).unwrap();
    fs::create_dir(&place).unwrap();
    check_it_is_refused(&mac);
    assert_eq!(list_names(&place), [""; 0]);
}

#[test]
fn a_file_or_a_folder_that_others_can_change_is_refused() {
    let mac = Mac::new();
    mac.write("sudo_local", MINE);
    fs::set_permissions(mac.locate("sudo_local"), Permissions::from_mode(0o666)).unwrap();
    check_it_is_refused(&mac);

    let mac = Mac::new();
    fs::set_permissions(mac.root.join("etc/pam.d"), Permissions::from_mode(0o777)).unwrap();
    check_it_is_refused(&mac);
}

#[test]
fn a_file_that_deepwash_does_not_understand_is_refused() {
    for text in ["auth optional a.so \\\n", "auth sufficent a.so\n"] {
        let mac = Mac::new();
        mac.write("sudo_local", text);
        check_it_is_refused(&mac);
        assert_eq!(mac.read().as_deref(), Some(text));
    }
    let mac = Mac::new();
    fs::write(mac.locate("sudo_local"), b"# caf\xe9\n").unwrap();
    fs::set_permissions(mac.locate("sudo_local"), Permissions::from_mode(0o444)).unwrap();
    check_it_is_refused(&mac);
}

#[test]
fn a_sudo_that_does_not_read_the_file_or_a_system_without_the_template_offers_nothing() {
    let old = Mac::new();
    old.write("sudo", "auth required pam_opendirectory.so\n");
    let other = Mac::new();
    fs::remove_file(other.locate("sudo_local.template")).unwrap();
    for mac in [old, other] {
        let refused = mac.switch(true).unwrap_err();
        assert!(
            matches!(refused, TouchIdError::NotOffered { .. }),
            "{refused}"
        );
        assert_eq!(mac.read(), None);
    }
}

#[test]
fn a_file_that_changed_after_the_preview_stays() {
    let mac = Mac::new();
    let change = mac.plan(true).unwrap().unwrap();
    mac.write("sudo_local", MINE);
    let refused = change_touch_id(&mac.tools(), &mac.dirs, &change).unwrap_err();
    assert!(matches!(refused, TouchIdError::Changed { .. }), "{refused}");
    assert_eq!(mac.read().as_deref(), Some(MINE));
}

fn check_it_is_refused(mac: &Mac) {
    for must_be_on in [true, false] {
        let refused = mac.switch(must_be_on).unwrap_err();
        assert!(
            matches!(refused, TouchIdError::Unusable { .. }),
            "{refused}"
        );
    }
    assert!(!mac.has_asked_sudo());
}
