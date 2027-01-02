use std::path::Path;

use crate::applications::read_agent;
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::checks::program::{Presence, WHY_NOT_IN_PATH, look_for_program};
use crate::upkeep::computer::Computer;

const OWN_FOLDER: &str = "Library/LaunchAgents";
const SHARED_FOLDERS: [&str; 2] = ["Library/LaunchAgents", "Library/LaunchDaemons"];
const ENDING: &str = ".plist";
const LARGEST_FILE: u64 = 1_000_000;

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    look_in(computer, &computer.home.join(OWN_FOLDER), &mut search);
    for folder in SHARED_FOLDERS {
        look_in(computer, &computer.root.join(folder), &mut search);
    }
    let describe = |count| {
        let programs = count_things(count, "background program is", "background programs are");
        format!("{programs} not there any more")
    };
    search.judge(describe, "Every background program is there")
}

fn look_in(computer: &Computer, folder: &Path, search: &mut Search) {
    let files = match computer.local.list_folder(folder) {
        Ok(files) => files,
        Err(problem) => return search.doubt_unless_missing(folder, &problem),
    };
    for file in files.iter().filter(|file| has_ending(file, &[ENDING])) {
        let content = match computer.local.read_start(file, LARGEST_FILE) {
            Ok(content) => content,
            Err(problem) => {
                search.doubt_unless_missing(file, &problem);
                continue;
            }
        };
        let name = file.to_string_lossy();
        let Some((_, program)) = read_agent(&content) else {
            search
                .doubts
                .push(format!("{name}: it does not tell its program"));
            continue;
        };
        let program = program.to_string_lossy();
        match look_for_program(computer, &program) {
            Presence::Here => {}
            Presence::Gone => search.found.push(format!("{name}: {program}")),
            Presence::NotInPath => search.doubts.push(format!("{name}: {WHY_NOT_IN_PATH}")),
            Presence::Unsure(why) => search.doubts.push(format!("{name}: {why}")),
        }
    }
}
