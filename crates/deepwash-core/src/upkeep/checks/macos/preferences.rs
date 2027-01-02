use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::exec::DAMAGED_PROPERTY_LISTS;
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const FOLDER: &str = "Library/Preferences";
const ENDING: &str = ".plist";
const FILES_IN_ONE_QUESTION: usize = 200;
const MARK_OF_A_GOOD_FILE: &str = ": OK";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let folder = computer.home.join(FOLDER);
    let mut search = Search::default();
    let files = match computer.local.list_folder(&folder) {
        Ok(files) => files,
        Err(problem) => {
            search.doubt(&folder, &problem);
            return search.judge(describe, "");
        }
    };
    let files = files.into_iter().filter(|file| has_ending(file, &[ENDING]));
    let readable: Vec<PathBuf> = files
        .filter(|file| is_readable(computer, file, &mut search))
        .collect();
    for files in readable.chunks(FILES_IN_ONE_QUESTION) {
        if let Err(why) = ask_about(computer, files, &mut search) {
            return Answer::unknown(why);
        }
    }
    search.judge(
        describe,
        "Every settings file that an application made can be read",
    )
}

fn is_readable(computer: &Computer, file: &Path, search: &mut Search) -> bool {
    let is_plain = file
        .to_str()
        .is_some_and(|name| !name.contains(char::is_control));
    if !is_plain {
        let shown = file.to_string_lossy();
        search.doubts.push(format!("{shown}: its name is unusual"));
        return false;
    }
    let content = computer.local.read_start(file, 1);
    if let Err(problem) = &content {
        search.doubt_unless_missing(file, problem);
    }
    content.is_ok()
}

fn ask_about(computer: &Computer, files: &[PathBuf], search: &mut Search) -> Result<(), String> {
    let names: Vec<&OsStr> = files.iter().map(|file| file.as_os_str()).collect();
    let answer = (computer.ask)(&DAMAGED_PROPERTY_LISTS, &names);
    let answer = answer.map_err(|error| error.to_string())?;
    let answer = String::from_utf8_lossy(&answer);
    let good = answer.lines();
    let good = good.filter_map(|line| line.trim_end().strip_suffix(MARK_OF_A_GOOD_FILE));
    let good: HashSet<&str> = good.collect();
    if good.is_empty() {
        return Err("plutil called no file good, so its answer is not trusted".into());
    }
    let names = files.iter().filter_map(|file| file.to_str());
    for name in names.filter(|name| !good.contains(name)) {
        if answer.contains(name) {
            search.found.push(name.to_string());
        } else {
            search
                .doubts
                .push(format!("{name}: plutil did not answer about it"));
        }
    }
    Ok(())
}

fn describe(count: usize) -> String {
    format!(
        "{} be read by its application",
        count_things(count, "settings file cannot", "settings files cannot")
    )
}
