use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::exec::owner::OwnerTools;
use crate::exec::owner::entries::EntryAnswer;
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::table::find_row;
use crate::exec::owner::tests::fixtures::{AGREEING_SUDO, MadeUpSystem, make_folder};
use crate::model::OwnerCommand;
use crate::safety::System;
use crate::safety::tests::fixtures::{GateOptions, TemporaryHome};

const CACHES: &str = "Library/Caches";
const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct SharedCaches {
    pub system: MadeUpSystem,
    pub place: PathBuf,
}

impl SharedCaches {
    pub fn new() -> Self {
        Self::inside(MadeUpSystem::new())
    }

    pub fn inside(system: MadeUpSystem) -> Self {
        let place = system.in_root(CACHES);
        make_folder(place.parent().unwrap());
        make_folder(&place);
        set_mode(&place, 0o1777);
        system.add_system_program("sudo", AGREEING_SUDO);
        system.add_program("usr/local/bin", "deepwash", "exit 9");
        Self { system, place }
    }

    pub fn tools(&self) -> OwnerTools {
        let mut tools = self.system.tools();
        tools.own_program = Some(self.system.in_root("usr/local/bin/deepwash"));
        tools
    }

    pub fn plant(&self, name: &str) -> PathBuf {
        let folder = self.place.join(name);
        make_folder(&folder);
        make_folder(&folder.join("deep"));
        for file in ["one", "deep/two"] {
            let file = folder.join(file);
            fs::write(&file, vec![1; 10_000]).unwrap();
            set_mode(&file, 0o644);
        }
        make_old(&folder);
        folder
    }

    pub fn list_found(&self) -> Vec<String> {
        self.list_found_with(&self.tools())
    }

    pub fn list_found_with(&self, tools: &OwnerTools) -> Vec<String> {
        let entries = tools.find_entries(&self.place, None).unwrap();
        entries.found.into_iter().map(|entry| entry.name).collect()
    }

    pub fn read_fingerprint(&self, name: &str) -> String {
        let entry = self.tools().examine(&self.place, name.into());
        entry.unwrap_or_else(|| panic!("{name}")).fingerprint
    }

    pub fn remove(&self, fingerprint: &str) -> EntryAnswer {
        self.remove_beside_mounts(fingerprint, Vec::new())
    }

    pub fn remove_beside_mounts(&self, fingerprint: &str, mounted: Vec<PathBuf>) -> EntryAnswer {
        let home = TemporaryHome::new();
        let options = GateOptions {
            mounted,
            ..GateOptions::default()
        };
        let gate = home.build_unguarded_gate(options).unwrap();
        self.tools().remove_entry(row(), fingerprint, gate)
    }
}

pub fn row() -> &'static OwnerRow {
    find_row(OwnerCommand::SystemCaches, System::MacOs).unwrap()
}

pub fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

pub fn make_old(path: &Path) {
    set_days(path, 30);
}

pub fn make_link_old(link: &Path) {
    let mut touching = Command::new("/usr/bin/touch");
    let touched = touching.args(["-h", "-d", "30 days ago"]).arg(link);
    assert!(touched.status().unwrap().success());
}

pub fn set_days(path: &Path, days: u32) {
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap().path();
            if !entry.is_symlink() {
                set_days(&entry, days);
            }
        }
    }
    let date = SystemTime::now() - ONE_DAY * days;
    File::open(path).unwrap().set_modified(date).unwrap();
}

pub fn expect_left(answer: EntryAnswer, expected: &str) {
    match answer {
        EntryAnswer::LeftWhole { reason } => assert!(reason.contains(expected), "{reason}"),
        answer => panic!("{expected}: {answer:?}"),
    }
}
