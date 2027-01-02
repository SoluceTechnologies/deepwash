use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::support::{MadeUpHome, PROGRAM, create_file, is_there};

const AGREES: &str = "[ \"$1\" = -v ] && exit 0
[ \"$2\" = -v ] && exit 0
/usr/bin/env > \"$SYSTEM/variables\"
echo \"$*\" > \"$SYSTEM/sudo.log\"
shift 3
DEEPWASH_TEST_SYSTEM=\"$SYSTEM\" exec \"$@\"";
const SAYS_NOTHING: &str = "[ \"$1\" = -v ] && exit 0
[ \"$2\" = -v ] && exit 0
exit 0";
const TOOL: &str = "com.example.tool";

struct MadeUpMac {
    home: MadeUpHome,
    root: PathBuf,
}

impl MadeUpMac {
    fn new(sudo: &str) -> Self {
        let home = MadeUpHome::new();
        let root = home.sandbox.join("system");
        for (folder, mode) in [
            ("", 0o755),
            ("usr", 0o755),
            ("usr/bin", 0o755),
            ("Library", 0o755),
            ("Library/Caches", 0o1777),
        ] {
            let folder = root.join(folder);
            fs::create_dir(&folder).unwrap();
            set_mode(&folder, mode);
        }
        let root = fs::canonicalize(root).unwrap();
        fs::copy(PROGRAM, root.join("usr/bin/deepwash")).unwrap();
        let script = format!("#!/bin/sh\nSYSTEM='{}'\n{sudo}\n", root.display());
        fs::write(root.join("usr/bin/sudo"), script).unwrap();
        for program in ["deepwash", "sudo"] {
            set_mode(&root.join("usr/bin").join(program), 0o755);
        }
        Self { home, root }
    }

    fn plant(&self, name: &str) -> PathBuf {
        let entry = self.root.join("Library/Caches").join(name);
        create_file(&entry.join("data"), 30, 20_000);
        set_mode(&entry, 0o755);
        set_mode(&entry.join("data"), 0o644);
        let date = SystemTime::now() - Duration::from_secs(30 * 24 * 60 * 60);
        fs::File::open(&entry).unwrap().set_modified(date).unwrap();
        entry
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the test starts its own copy of the program, in a made-up system"
    )]
    fn run(&self, arguments: &[&str]) -> (i32, Value) {
        let output = self
            .home
            .isolate(Command::new(self.root.join("usr/bin/deepwash")))
            .env("DEEPWASH_TEST_SYSTEM", &self.root)
            .current_dir("/")
            .args(arguments)
            .arg("--json")
            .output()
            .unwrap();
        let messages = String::from_utf8_lossy(&output.stderr).into_owned();
        let document = serde_json::from_slice(&output.stdout);
        let document = document.unwrap_or_else(|error| panic!("{error}: {messages}"));
        (output.status.code().unwrap(), document)
    }

    fn find(&self, name: &str) -> Value {
        let (_, document) = self.run(&["clean"]);
        let start = format!("owner:system-caches:{name}:");
        let mut items = document["items"].as_array().unwrap().iter();
        let found = items.find(|item| item["id"].as_str().unwrap().starts_with(&start));
        found
            .unwrap_or_else(|| panic!("no {name} in {document:#}"))
            .clone()
    }

    fn read_journal(&self) -> String {
        let (_, document) = self.run(&["history"]);
        document.to_string()
    }
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn sudo_removes_the_chosen_entry_alone_and_the_parent_writes_the_journal() {
    let mac = MadeUpMac::new(AGREES);
    let (entry, other) = (mac.plant(TOOL), mac.plant("other"));
    let item = mac.find(TOOL);
    assert_eq!(item["ticked"], false);
    assert!(is_there(&entry));
    let id = item["id"].as_str().unwrap();
    let (code, document) = mac.run(&["clean", "--apply", "--yes", "--select", id]);
    assert_eq!(code, 0, "{document:#}");
    assert!(!is_there(&entry) && is_there(&other), "{document:#}");
    let words = fs::read_to_string(mac.root.join("sudo.log")).unwrap();
    let fingerprint = id.rsplit(':').next().unwrap();
    let expected = format!(
        "-H -n -- {}/usr/bin/deepwash elevated system-caches --expect {fingerprint}\n",
        mac.root.display()
    );
    assert_eq!(words, expected);
    let variables = fs::read_to_string(mac.root.join("variables")).unwrap();
    assert!(!variables.contains("DEEPWASH"), "{variables}");
    assert!(!variables.contains("HOME="), "{variables}");
    let journal = mac.read_journal();
    assert!(
        journal.contains(TOOL) && journal.contains("removed"),
        "{journal}"
    );
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_entry_whose_removal_gave_no_answer_is_reported_as_not_known() {
    let mac = MadeUpMac::new(SAYS_NOTHING);
    mac.plant(TOOL);
    let item = mac.find(TOOL);
    let id = item["id"].as_str().unwrap();
    let (code, document) = mac.run(&["clean", "--apply", "--yes", "--select", id]);
    assert_eq!(code, 1, "{document:#}");
    let text = document.to_string();
    assert!(text.contains("What it removed is not known"), "{text}");
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_kept_folder_stops_the_parent_before_it_starts_the_child() {
    let mac = MadeUpMac::new(AGREES);
    let entry = mac.plant(TOOL);
    let item = mac.find(TOOL);
    let id = item["id"].as_str().unwrap();
    let keep = format!("keep = ['{}']", entry.display());
    mac.home.write_config(&keep);
    let (code, document) = mac.run(&["clean", "--apply", "--yes", "--select", id]);
    assert_eq!(code, 3, "{document:#}");
    assert!(is_there(&entry) && !is_there(&mac.root.join("sudo.log")));
}
