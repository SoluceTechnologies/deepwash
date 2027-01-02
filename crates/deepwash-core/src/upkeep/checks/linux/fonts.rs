use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::upkeep::answer::{Answer, Search};
use crate::upkeep::checks::folders::walk;
use crate::upkeep::checks::linux::data_folders::{find_user_folder, list_system_folders};
use crate::upkeep::computer::Computer;

const SHARED_CACHES: [&str; 2] = ["var/cache/fontconfig", "usr/lib/fontconfig/cache"];
const MARK_OF_A_CACHE: &str = ".cache-";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    let own = [
        find_user_folder(computer, "fonts"),
        computer.home.join(".fonts"),
    ];
    let folders = own
        .into_iter()
        .chain(list_system_folders(computer, "fonts"));
    let changed = folders
        .filter_map(|folder| find_last_change(computer, &folder, &mut search))
        .max();
    let own = computer.find_folder("XDG_CACHE_HOME", ".cache");
    let caches = SHARED_CACHES.map(|folder| computer.root.join(folder));
    let written = find_last_cache(computer, caches, own.join("fontconfig"), &mut search);
    if !search.doubts.is_empty() {
        return search.judge(|_| String::new(), "");
    }
    let Some(changed) = changed else {
        return Answer::not_needed("No folder of fonts was found");
    };
    match written {
        None => Answer::unknown("The list of fontconfig was not found in its usual places"),
        Some(_) if changed > computer.now => {
            Answer::unknown("A folder of fonts has a date in the future")
        }
        Some(written) if changed > written => {
            Answer::needed("A folder of fonts changed after this list was written")
        }
        Some(_) => Answer::not_needed("The list is newer than every folder of fonts"),
    }
}

fn find_last_change(computer: &Computer, folder: &Path, search: &mut Search) -> Option<SystemTime> {
    let real = match computer.local.resolve(folder) {
        Ok(real) => real,
        Err(problem) => {
            search.doubt_unless_missing(folder, &problem);
            return None;
        }
    };
    let found = computer.local.describe(&real).ok();
    let mut last = found.and_then(|found| found.modified().ok());
    walk(computer, &real, search, &mut |_, found, _| {
        if found.is_dir() {
            last = last.max(found.modified().ok());
        }
    });
    last
}

fn find_last_cache(
    computer: &Computer,
    shared: [PathBuf; 2],
    own: PathBuf,
    search: &mut Search,
) -> Option<SystemTime> {
    let mut last = None;
    for folder in shared.into_iter().chain([own]) {
        walk(computer, &folder, search, &mut |path, found, _| {
            if found.is_file() && path.to_string_lossy().contains(MARK_OF_A_CACHE) {
                last = last.max(found.modified().ok());
            }
        });
    }
    last
}
