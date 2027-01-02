use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::folders::is_link_to_nowhere;
use crate::applications::NotLocal;
use crate::sanitize::clean_text;
use crate::upkeep::answer::{Search, count_things};
use crate::upkeep::computer::Computer;

const PLACES_OF_OTHER_DISKS: [&str; 4] = ["media", "mnt", "run/media", "Volumes"];
const ENDING_OF_PROGRAMS: &str = "exe";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Presence {
    Here,
    Gone,
    NotInPath,
    Unsure(String),
}

pub(super) fn look_for_program(computer: &Computer, program: &str) -> Presence {
    let path = Path::new(program);
    if program.contains(char::REPLACEMENT_CHARACTER) {
        return Presence::Unsure("the name of its program cannot be read".into());
    }
    if path.is_absolute() {
        return look_for_file(computer, path);
    }
    if is_in_a_folder_of_programs(computer, path) {
        return Presence::Here;
    }
    Presence::NotInPath
}

pub(super) fn note_what_was_left_out(search: &mut Search, count: usize) {
    if count > 0 {
        let entries = count_things(count, "entry was", "entries were");
        let why = "their program has no folder and is not in PATH";
        search.notes.push(format!("{entries} left out: {why}"));
    }
}

pub(super) fn look_for_file(computer: &Computer, path: &Path) -> Presence {
    let problem = match computer.local.resolve(path) {
        Ok(_) => return Presence::Here,
        Err(problem) => problem,
    };
    let shown = clean_text(path.as_os_str());
    if !is_link_to_nowhere(&problem) {
        return Presence::Unsure(format!("'{shown}' {problem}"));
    }
    if may_be_on_another_disk(computer, path) || leads_to_another_disk(computer, &problem) {
        return Presence::Unsure(format!("'{shown}' may be on a disk that is not connected"));
    }
    Presence::Gone
}

fn is_in_a_folder_of_programs(computer: &Computer, name: &Path) -> bool {
    let search_path = (computer.find_variable)("PATH").unwrap_or_default();
    let mut folders = env::split_paths(&search_path).filter(|folder| folder.is_absolute());
    folders.any(|folder| {
        let program = folder.join(name);
        let with_ending = program.with_extension(ENDING_OF_PROGRAMS);
        [program, with_ending]
            .iter()
            .any(|program| computer.local.resolve(program).is_ok())
    })
}

fn leads_to_another_disk(computer: &Computer, problem: &NotLocal) -> bool {
    let NotLocal::LeadsNowhere(link) = problem else {
        return false;
    };
    let target = fs::read_link(link);
    target.is_ok_and(|target| may_be_on_another_disk(computer, &target))
}

fn may_be_on_another_disk(computer: &Computer, path: &Path) -> bool {
    let mut places = PLACES_OF_OTHER_DISKS.iter();
    let is_below = places.any(|place| path.starts_with(computer.root.join(place)));
    is_below || is_on_a_missing_drive(path)
}

fn is_on_a_missing_drive(path: &Path) -> bool {
    let drive: Option<PathBuf> = path.ancestors().last().map(Path::to_path_buf);
    cfg!(windows) && drive.is_some_and(|drive| fs::symlink_metadata(drive).is_err())
}
