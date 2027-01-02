use std::path::Path;

use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::program::{Presence, look_for_file};
use crate::upkeep::computer::Computer;

const OWN_FOLDER: &str = ".local/bin";
const SHARED_FOLDERS: [&str; 2] = ["usr/local/bin", "usr/local/sbin"];

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    look_in(computer, &computer.home.join(OWN_FOLDER), &mut search);
    for folder in SHARED_FOLDERS {
        look_in(computer, &computer.root.join(folder), &mut search);
    }
    let describe = |count| {
        format!(
            "{} to nothing",
            count_things(count, "command leads", "commands lead")
        )
    };
    search.judge(describe, "Each command that is a link leads to a file")
}

fn look_in(computer: &Computer, folder: &Path, search: &mut Search) {
    let entries = match computer.local.list_folder(folder) {
        Ok(entries) => entries,
        Err(problem) => return search.doubt_unless_missing(folder, &problem),
    };
    for entry in entries {
        match computer.local.describe(&entry) {
            Ok(found) if !found.is_symlink() => continue,
            Ok(_) => {}
            Err(problem) => {
                search.doubt_unless_missing(&entry, &problem);
                continue;
            }
        }
        match look_for_file(computer, &entry) {
            Presence::Here => {}
            Presence::Gone => search.found.push(entry.to_string_lossy().into_owned()),
            Presence::NotInPath => {}
            Presence::Unsure(why) => search.doubts.push(why),
        }
    }
}
