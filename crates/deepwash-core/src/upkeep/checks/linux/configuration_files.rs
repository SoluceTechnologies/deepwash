use std::fs::Metadata;
use std::path::Path;

use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::{has_ending, walk};
use crate::upkeep::computer::Computer;

const FOLDER: &str = "etc";
const ENDINGS_OF_NEW_VERSIONS: [&str; 4] = [".dpkg-dist", ".ucf-dist", ".rpmnew", ".pacnew"];

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    let folder = computer.root.join(FOLDER);
    let mut look = |path: &Path, found: &Metadata, search: &mut Search| {
        if found.is_file() && has_ending(path, &ENDINGS_OF_NEW_VERSIONS) {
            search.found.push(path.to_string_lossy().into_owned());
        }
    };
    let closed = walk(computer, &folder, &mut search, &mut look);
    if !closed.is_empty() {
        let folders = count_things(closed.len(), "folder is", "folders are");
        let note = format!("{folders} closed to this account");
        search.notes.push(note);
    }
    let nothing = if closed.is_empty() {
        "No new settings file waits below /etc"
    } else {
        "No new settings file waits in the folders of /etc that you may read"
    };
    let describe = |count| {
        let files = count_things(count, "new settings file waits", "new settings files wait");
        format!("{files} beside the one in use")
    };
    search.judge(describe, nothing)
}
