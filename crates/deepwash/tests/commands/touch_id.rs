use std::fs;

use crate::made_up_system::MadeUpSystem;
use crate::owner::{run, run_json};
use crate::support::is_there;

const SUDO: &str = "auth       include        sudo_local
auth       sufficient     pam_smartcard.so
auth       required       pam_opendirectory.so
";
const LINE: &str = "#auth       sufficient     pam_tid.so";

fn make_mac(local: Option<&str>) -> MadeUpSystem {
    let mac = MadeUpSystem::new();
    let folder = mac.root.join("etc/pam.d");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("sudo"), SUDO).unwrap();
    fs::write(
        folder.join("sudo_local.template"),
        format!("# Apple\n{LINE}\n"),
    )
    .unwrap();
    if let Some(local) = local {
        fs::write(folder.join("sudo_local"), local).unwrap();
    }
    mac
}

fn check_order(text: &str, steps: &[&str]) {
    let mut rest = text;
    for step in steps {
        let (_, after) = rest
            .split_once(step)
            .unwrap_or_else(|| panic!("{step}: {text}"));
        rest = after;
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_mac_where_it_is_off_gets_the_steps_in_a_safe_order() {
    let mac = make_mac(None);
    let ran = run(&mac, &["touchid"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let folder = mac.root.join("etc/pam.d");
    let folder = folder.display();
    let copy = format!("sudo cp {folder}/sudo_local.template {folder}/sudo_local\n");
    let take_back = format!("rm {folder}/sudo_local\n");
    check_order(
        &ran.results,
        &[
            "Touch ID for sudo: off",
            "1. Open a second terminal, run 'sudo -s'",
            &copy,
            LINE,
            "'sudo -k true'",
            "close the root shell",
            &take_back,
            "over ssh",
            "Deepwash changed nothing.",
        ],
    );
    assert!(!ran.results.contains("warning"), "{}", ran.results);
    assert!(!mac.has("etc/pam.d/sudo_local") && !mac.has("sudo.log"));
    assert!(!is_there(&mac.home.locate_dirs().state));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_file_that_is_there_is_never_copied_over_nor_removed() {
    for (local, needed) in [
        (format!("{LINE}\n"), "take only the '#' away"),
        (
            "auth optional pam_reattach.so\n".into(),
            "add this line at the end",
        ),
        (
            "auth sufficient pam_tid.so\n".into(),
            "put a '#' before the line",
        ),
    ] {
        let ran = run(&make_mac(Some(&local)), &["touchid"]);
        assert_eq!(ran.code, 0, "{ran:?}");
        assert!(ran.results.contains(needed), "{}", ran.results);
        for harmful in ["sudo cp", "run there: rm"] {
            assert!(!ran.results.contains(harmful), "{}", ran.results);
        }
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_second_factor_and_an_organisation_give_a_warning() {
    let mac = make_mac(None);
    let sudo = mac.root.join("etc/pam.d/sudo");
    fs::write(sudo, format!("{SUDO}auth required pam_second_factor.so\n")).unwrap();
    let ran = run(&mac, &["touchid"]);
    assert!(ran.results.contains("maybe a second factor"), "{ran:?}");

    let managed = "private/var/db/ManagedConfigurationFiles/com.apple.pam/etc/pam.d";
    let managed = mac.root.join(managed);
    fs::create_dir_all(&managed).unwrap();
    fs::write(managed.join("sudo"), "").unwrap();
    let ran = run(&mac, &["touchid"]);
    assert!(ran.results.contains("An organisation manages"), "{ran:?}");
    assert!(!ran.results.contains("To switch it on"), "{ran:?}");

    let (code, document) = run_json(&mac, &["touchid"]);
    assert_eq!(code, 0);
    let expected = serde_json::json!({
        "state": "off", "skips_other_rules": true, "managed": true
    });
    assert_eq!(document["touch_id"], expected);
}
