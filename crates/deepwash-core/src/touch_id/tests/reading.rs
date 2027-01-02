use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use tempfile::TempDir;

use super::text::{SUDO, TEMPLATE};
use crate::exec::OwnerTools;
use crate::touch_id::{Managed, TouchId, TouchIdError, TouchIdState, read_touch_id};

const MANAGED: &str = "private/var/db/ManagedConfigurationFiles/com.apple.pam/etc/pam.d";

struct Mac(TempDir);

impl Mac {
    fn new() -> Self {
        let mac = Self(TempDir::new().unwrap());
        mac.write("etc/pam.d/sudo", SUDO);
        mac.write("etc/pam.d/sudo_local.template", TEMPLATE);
        mac
    }

    fn with_local(text: &str) -> Self {
        let mac = Self::new();
        mac.write("etc/pam.d/sudo_local", text);
        mac
    }

    fn write(&self, place: &str, text: &str) -> PathBuf {
        let file = self.0.path().join(place);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    fn try_to_read(&self) -> Result<TouchId, TouchIdError> {
        read_touch_id(&OwnerTools::in_folder(self.0.path()))
    }

    fn read(&self) -> TouchId {
        self.try_to_read().unwrap()
    }
}

#[test]
fn a_new_mac_is_off_and_has_no_local_file() {
    let found = Mac::new().read();
    assert_eq!(found.state, TouchIdState::Off);
    assert!(!found.is_local_there && found.has_line_to_uncomment);
    assert!(!found.skips_other_rules);
    assert_eq!(found.managed, Managed::No);
    assert_eq!(found.line_of_apple, "#auth       sufficient     pam_tid.so");
}

#[test]
fn each_way_to_switch_it_on_is_told_apart() {
    let by_apple = TEMPLATE.replace("#auth", "auth");
    assert_eq!(Mac::with_local(&by_apple).read().state, TouchIdState::On);
    let other = "auth sufficient pam_tid.so nullok";
    let by_another = TouchIdState::OnByAnotherLine(other.into());
    assert_eq!(Mac::with_local(other).read().state, by_another);
    let in_sudo = Mac::new();
    in_sudo.write(
        "etc/pam.d/sudo",
        &format!("auth sufficient pam_tid.so\n{SUDO}"),
    );
    assert_eq!(in_sudo.read().state, TouchIdState::OnInSudoItself);
}

#[test]
fn a_local_file_without_the_line_of_apple_is_told() {
    assert!(Mac::with_local(TEMPLATE).read().has_line_to_uncomment);
    let found = Mac::with_local("auth optional pam_reattach.so\n").read();
    assert!(found.is_local_there && !found.has_line_to_uncomment);
}

#[test]
fn a_second_factor_after_the_include_is_told() {
    let mac = Mac::new();
    mac.write(
        "etc/pam.d/sudo",
        &format!("{SUDO}auth required pam_second_factor.so\n"),
    );
    assert!(mac.read().skips_other_rules);
}

#[test]
fn the_files_of_an_organisation_are_told_and_a_closed_folder_is_not_known() {
    for name in ["sudo", "sudo_local"] {
        let mac = Mac::new();
        mac.write(&format!("{MANAGED}/{name}"), "");
        assert_eq!(mac.read().managed, Managed::Yes);
    }
    let mac = Mac::new();
    let other = mac.write(&format!("{MANAGED}/other"), "");
    assert_eq!(mac.read().managed, Managed::No);
    let folder = other.parent().unwrap();
    fs::set_permissions(folder, Permissions::from_mode(0o000)).unwrap();
    let managed = mac.read().managed;
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    let is_root = crate::platform::is_root_user();
    assert_eq!(
        managed,
        if is_root {
            Managed::No
        } else {
            Managed::NotKnown
        }
    );
}

#[test]
fn a_mac_without_the_include_or_the_template_offers_nothing() {
    let old = Mac::new();
    old.write("etc/pam.d/sudo", "auth required pam_opendirectory.so\n");
    let other = Mac::new();
    fs::remove_file(other.0.path().join("etc/pam.d/sudo_local.template")).unwrap();
    for mac in [old, other] {
        let refused = mac.try_to_read().unwrap_err();
        assert!(
            matches!(refused, TouchIdError::NotOffered { .. }),
            "{refused}"
        );
    }
}

#[test]
fn a_file_that_is_not_understood_gives_no_answer() {
    for text in ["auth optional a.so \\\n", "auth sufficent pam_tid.so\n"] {
        let unknown = Mac::with_local(text).try_to_read().unwrap_err();
        assert!(
            matches!(unknown, TouchIdError::NotKnown { .. }),
            "{unknown}"
        );
    }
}
