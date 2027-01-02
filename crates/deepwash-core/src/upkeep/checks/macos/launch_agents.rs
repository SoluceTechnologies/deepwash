use std::path::Path;

use crate::applications::read_agent;
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::checks::program::{Presence, look_for_program, note_what_was_left_out};
use crate::upkeep::computer::Computer;

const OWN_FOLDER: &str = "Library/LaunchAgents";
const SHARED_FOLDERS: [&str; 2] = ["Library/LaunchAgents", "Library/LaunchDaemons"];
const ENDING: &str = ".plist";
const LARGEST_FILE: u64 = 1_000_000;

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    let shared = SHARED_FOLDERS.map(|folder| computer.root.join(folder));
    let folders = [computer.home.join(OWN_FOLDER)].into_iter().chain(shared);
    let left_out = folders.map(|folder| look_in(computer, &folder, &mut search));
    let left_out = left_out.sum();
    note_what_was_left_out(&mut search, left_out);
    let describe = |count| {
        let programs = count_things(count, "background program is", "background programs are");
        format!("{programs} not there any more")
    };
    search.judge(describe, "No background program was found to be gone")
}

fn look_in(computer: &Computer, folder: &Path, search: &mut Search) -> usize {
    let mut left_out = 0;
    let files = match computer.local.list_folder(folder) {
        Ok(files) => files,
        Err(problem) => {
            search.doubt_unless_missing(folder, &problem);
            return left_out;
        }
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
            Presence::NotInPath => left_out += 1,
            Presence::Unsure(why) => search.doubts.push(format!("{name}: {why}")),
        }
    }
    left_out
}
