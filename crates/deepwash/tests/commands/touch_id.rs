use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO};
use crate::owner::{run, run_json};
use crate::support::{is_there, report_not_run};

const MINE: &str = "auth optional pam_reattach.so\n";
const LINE: &str =
    "auth       sufficient     pam_tid.so     # written by 'deepwash touchid enable'\n";
const INSTALL: &str = "/bin/cp \"$8\" \"$9\" && /bin/chmod 0444 \"$9\"";

struct Mac(MadeUpSystem);

impl Mac {
    fn new() -> Self {
        let mac = Self(MadeUpSystem::new());
        let folder = mac.0.root.join("etc/pam.d");
        fs::create_dir_all(&folder).unwrap();
        for folder in [folder.parent().unwrap(), &folder] {
            fs::set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
        }
        mac.0.add_program("usr/bin/install", INSTALL);
        mac.0.add_program("usr/bin/mv", "exec /bin/mv \"$@\"");
        mac.0.add_program("usr/bin/rm", "exec /bin/rm \"$@\"");
        for (name, text) in [
            ("sudo", "auth include sudo_local\n"),
            ("sudo_local.template", "#auth sufficient pam_tid.so\n"),
            ("sudo_local", MINE),
        ] {
            fs::write(mac.locate(name), text).unwrap();
            fs::set_permissions(mac.locate(name), Permissions::from_mode(0o644)).unwrap();
        }
        mac
    }

    fn locate(&self, name: &str) -> PathBuf {
        self.0.root.join("etc/pam.d").join(name)
    }

    fn read(&self) -> String {
        fs::read_to_string(self.locate("sudo_local")).unwrap()
    }

    fn grant(&self) {
        fs::write(self.0.root.join("granted"), "").unwrap();
    }

    fn run_in_a_terminal(&self, arguments: &str, typed: &str) -> Option<Answered> {
        let settings = Settings {
            variables: &[("DEEPWASH_TEST_SYSTEM", self.0.write_root())],
            is_in_sandbox: false,
            ..Settings::default()
        };
        let command = format!("cd /; \"$DEEPWASH\" touchid {arguments}");
        let Some(script) = GuardedScript::start(&self.0.home, &command, &settings) else {
            report_not_run("the program 'script' is not installed");
            return None;
        };
        let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
        Some(answer(script, "", is_asked, typed))
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_preview_shows_the_whole_file_and_writes_nothing() {
    let mac = Mac::new();
    for options in [
        &["touchid", "enable"][..],
        &["touchid", "enable", "--apply", "--dry-run"],
    ] {
        let ran = run(&mac.0, options);
        assert_eq!(ran.code, 0, "{ran:?}");
        for text in [
            "Touch ID for sudo: off",
            &format!("  {}  {}", MINE, LINE),
            "/usr/bin/install -S -o root -g wheel -m 0444",
            "/usr/bin/mv -f",
            "over ssh",
            "pam_tid.c",
            "Nothing was changed",
        ] {
            assert!(ran.results.contains(text), "{text}:\n{}", ran.results);
        }
    }
    assert_eq!(mac.read(), MINE);
    assert!(!is_there(&mac.0.home.locate_dirs().state));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_script_switches_it_on_and_off_again() {
    let mac = Mac::new();
    mac.grant();
    let (code, document) = run_json(&mac.0, &["touchid", "enable", "--apply"]);
    assert_eq!(code, 0, "{document:#}");
    assert_eq!(mac.read(), format!("{MINE}{LINE}"));
    let entry = &document["touch_id"];
    assert_eq!(entry["changed"], true);
    assert_eq!(entry["state"], "on");
    assert_eq!(entry["change"]["contents"], mac.read());
    assert_eq!(document["dry_run"], false);

    let again = run(&mac.0, &["touchid", "enable", "--apply"]);
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.results.contains("Touch ID for sudo: on"), "{again:?}");

    let off = run(&mac.0, &["touchid", "disable", "--apply", "--yes"]);
    assert_eq!(off.code, 0, "{off:?}");
    assert_eq!(mac.read(), MINE);
    let (_, document) = run_json(&mac.0, &["touchid", "status"]);
    assert_eq!(document["touch_id"]["state"], "off");
    assert_eq!(document["touch_id"]["change"], serde_json::Value::Null);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_line_written_by_hand_is_refused_with_what_to_do() {
    let mac = Mac::new();
    fs::write(mac.locate("sudo_local"), "auth sufficient pam_tid.so\n").unwrap();
    mac.grant();
    let ran = run(&mac.0, &["touchid", "disable", "--apply"]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(ran.messages.contains("not through Deepwash"), "{ran:?}");
    assert_eq!(mac.read(), "auth sufficient pam_tid.so\n");
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_terminal_is_asked_first_and_then_sudo() {
    let mac = Mac::new();
    let Some(no) = mac.run_in_a_terminal("enable --apply", "n\n") else {
        return;
    };
    assert_eq!(no.code, 0, "{}", no.text);
    assert!(no.text.contains("Nothing was changed."), "{}", no.text);
    assert!(!no.text.contains(QUESTION_OF_SUDO), "{}", no.text);
    assert_eq!(mac.read(), MINE);

    let typed = "y\nwrong\n";
    let wrong = mac.run_in_a_terminal("enable --apply", typed).unwrap();
    assert_eq!(wrong.code, 1, "{}", wrong.text);
    assert!(wrong.text.contains("nothing was changed"), "{}", wrong.text);
    assert_eq!(mac.read(), MINE);

    let typed = format!("y\n{PASSWORD}\n");
    let yes = mac.run_in_a_terminal("enable --apply", &typed).unwrap();
    assert_eq!(yes.code, 0, "{}", yes.text);
    let (before, after) = yes.text.split_once("[y/N]").unwrap();
    assert!(before.contains("pam_tid.so") && after.contains(QUESTION_OF_SUDO));
    assert!(after.contains("Done."), "{after}");
    assert_eq!(mac.read(), format!("{MINE}{LINE}"));
}
