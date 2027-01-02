use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const PLACES: [&str; 23] = [
    "/var/log/apt",
    "/var/log/dnf5.log",
    "/var/log/dpkg.log",
    "/var/log/pacman.log",
    "/var/log/zypper.log",
    "/var/log/zypp",
    "/var/cache/apt",
    "/var/cache/libdnf5",
    "/var/cache/pacman",
    "/var/cache/zypp",
    "/var/lib/apt",
    "/var/lib/dnf",
    "/var/lib/dpkg",
    "/var/lib/flatpak",
    "/var/lib/pacman",
    "/var/lib/rpm",
    "/var/lib/snapd",
    "/var/lib/zypp",
    "/var/tmp",
    "/usr/lib/sysimage",
    "/etc/apt",
    "/etc/dnf",
    "/etc/zypp",
];
const PLACES_OF_ALL_PROGRAMS: [&str; 2] = ["/run", "/tmp"];
const MADE_BY_READING_THE_DATABASE_OF_RPM: [&str; 2] = ["rpmdb.sqlite-shm", "rpmdb.sqlite-wal"];
const START_OF_OUR_FOLDERS: &str = "deepwash-";

type State = (u64, Option<SystemTime>);

pub fn list_what_a_question_could_write() -> BTreeMap<PathBuf, State> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap();
    let mut found = BTreeMap::new();
    for place in PLACES.iter().map(PathBuf::from).chain([home]) {
        visit(&place, &mut found);
    }
    for shared in PLACES_OF_ALL_PROGRAMS {
        for entry in fs::read_dir(shared).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(START_OF_OUR_FOLDERS) {
                visit(&entry.path(), &mut found);
            }
        }
    }
    found
}

fn visit(path: &Path, found: &mut BTreeMap<PathBuf, State>) {
    let Ok(metadata) = path.symlink_metadata() else {
        return;
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if MADE_BY_READING_THE_DATABASE_OF_RPM.contains(&name.as_ref()) {
        return;
    }
    let holds_that_database = metadata.is_dir() && name == "rpm";
    let changed = metadata.modified().ok().filter(|_| !holds_that_database);
    let length = if metadata.is_file() {
        metadata.len()
    } else {
        0
    };
    found.insert(path.to_path_buf(), (length, changed));
    if metadata.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            visit(&entry.path(), found);
        }
    }
}
