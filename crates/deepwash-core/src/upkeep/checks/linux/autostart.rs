use std::collections::HashSet;
use std::path::Path;

use crate::applications::{NotLocal, find_key, find_program};
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::checks::program::{Presence, look_for_program};
use crate::upkeep::computer::Computer;

const LARGEST_ENTRY: u64 = 1_000_000;
const FOLDER: &str = "autostart";
const ENDING: &str = ".desktop";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let own = computer.find_folder("XDG_CONFIG_HOME", ".config");
    let shared = computer.list_folders("XDG_CONFIG_DIRS", "etc/xdg");
    let mut search = Search::default();
    let mut known = HashSet::new();
    let mut left_out = 0;
    for folder in [own].into_iter().chain(shared) {
        let folder = folder.join(FOLDER);
        let entries = match computer.local.list_folder(&folder) {
            Ok(entries) => entries,
            Err(problem) => {
                search.doubt_unless_missing(&folder, &problem);
                continue;
            }
        };
        for entry in entries.iter().filter(|entry| has_ending(entry, &[ENDING])) {
            let is_the_first = known.insert(entry.file_name().map(ToOwned::to_owned));
            if is_the_first {
                look_at(computer, entry, &mut search, &mut left_out);
            }
        }
    }
    let describe = |count| {
        let programs = count_things(count, "program is", "programs are");
        format!("{programs} to start at login and not there")
    };
    if left_out > 0 {
        let entries = count_things(left_out, "entry was", "entries were");
        let why = "their program has no folder and is not in PATH";
        search.notes.push(format!("{entries} left out: {why}"));
    }
    search.judge(
        describe,
        "No program to start at login was found to be gone",
    )
}

fn look_at(computer: &Computer, entry: &Path, search: &mut Search, left_out: &mut usize) {
    let content = match computer.local.read_start(entry, LARGEST_ENTRY) {
        Ok(content) => String::from_utf8_lossy(&content).into_owned(),
        Err(NotLocal::Missing) => return,
        Err(problem) => return search.doubt(entry, &problem),
    };
    if is_switched_off(&content) || is_for_another_desktop(computer, &content) == Some(true) {
        return;
    }
    let needed = find_key(&content, "TryExec").filter(|program| !program.is_empty());
    if needed.is_some_and(|program| look_for_program(computer, program) != Presence::Here) {
        return;
    }
    let Some(program) = find_key(&content, "Exec").and_then(find_program) else {
        return;
    };
    let name = entry.file_name().unwrap_or_default().to_string_lossy();
    match look_for_program(computer, &program) {
        Presence::Here => {}
        Presence::Gone if is_for_another_desktop(computer, &content).is_none() => {
            let why =
                format!("{name}: it may be for another desktop, and '{program}' is not there");
            search.doubts.push(why);
        }
        Presence::Gone => search.found.push(format!("{name}: {program}")),
        Presence::NotInPath => *left_out += 1,
        Presence::Unsure(why) => search.doubts.push(format!("{name}: {why}")),
    }
}

fn is_switched_off(content: &str) -> bool {
    find_key(content, "Hidden") == Some("true")
        || find_key(content, "X-GNOME-Autostart-enabled") == Some("false")
}

fn is_for_another_desktop(computer: &Computer, content: &str) -> Option<bool> {
    let only = find_key(content, "OnlyShowIn");
    let never = find_key(content, "NotShowIn");
    if only.is_none() && never.is_none() {
        return Some(false);
    }
    let desktops = (computer.find_variable)("XDG_CURRENT_DESKTOP")?;
    let desktops = desktops.to_str()?;
    let names_this_one = |list: &str| {
        let mut names = list.split(';').filter(|name| !name.is_empty());
        names.any(|name| desktops.split(':').any(|desktop| desktop == name))
    };
    Some(only.is_some_and(|list| !names_this_one(list)) || never.is_some_and(names_this_one))
}
