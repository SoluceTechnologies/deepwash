use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::computer::TestComputer;
use crate::exec::{FAILED_SERVICES, TRIM_TIMER};
use crate::safety::System;
use crate::upkeep::table::list_rows;

type State = (SystemTime, Option<Vec<u8>>);

fn read_everything(folder: &Path, state: &mut BTreeMap<PathBuf, State>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let found = fs::symlink_metadata(&path).unwrap();
        let content = found.is_file().then(|| fs::read(&path).unwrap());
        state.insert(path.clone(), (found.modified().unwrap(), content));
        if found.is_dir() {
            read_everything(&path, state);
        }
    }
}

fn fill_with_work_for_each_check() -> TestComputer {
    let mut computer = TestComputer::with_systemd();
    let entry = "[Desktop Entry]\nExec=/gone\nMimeType=text/plain;\n";
    for place in [
        "home/lena/.config/autostart/a.desktop",
        "home/lena/.local/share/applications/a.desktop",
        "usr/share/applications/a.desktop",
    ] {
        computer.write(place, entry);
    }
    for place in [
        "etc/acme.pacnew",
        "usr/share/fonts/acme.ttf",
        "var/cache/fontconfig/a.cache-9",
        "usr/share/mime/packages/acme.xml",
        "home/lena/Library/LaunchAgents/a.plist",
        "home/lena/Library/Preferences/a.plist",
    ] {
        computer.write(place, "made up");
    }
    computer.link("usr/local/bin/gone", "nowhere");
    computer.make_folder("run/systemd/resolve");
    computer.answer(&FAILED_SERVICES, "a.service loaded failed failed A\n");
    computer.answer(&TRIM_TIMER, "ActiveState=inactive\n");
    computer
}

#[test]
fn no_check_writes_anything() {
    let computer = fill_with_work_for_each_check();
    let mut before = BTreeMap::new();
    read_everything(&computer.root, &mut before);
    assert!(before.len() > 20);
    for system in [System::Linux, System::MacOs, System::Windows] {
        computer.check_all(list_rows(system));
    }
    let mut after = BTreeMap::new();
    read_everything(&computer.root, &mut after);
    assert!(before == after);
}
