use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};

use crate::applications::NotLocal;
use crate::upkeep::answer::Search;
use crate::upkeep::computer::Computer;

const MOST_FOLDERS: usize = 20_000;

pub(super) fn walk(
    computer: &Computer,
    top: &Path,
    search: &mut Search,
    look: &mut dyn FnMut(&Path, &Metadata, &mut Search),
) {
    let mut waiting: Vec<PathBuf> = vec![top.to_path_buf()];
    let mut read = 0;
    while let Some(folder) = waiting.pop() {
        if computer.cancel.is_cancelled() {
            return;
        }
        read += 1;
        if read > MOST_FOLDERS {
            let problem = io::Error::other("it holds too many folders");
            search.doubt(top, &problem.into());
            return;
        }
        let entries = match computer.local.list_folder(&folder) {
            Ok(entries) => entries,
            Err(problem) => {
                search.doubt_unless_missing(&folder, &problem);
                continue;
            }
        };
        for entry in entries {
            match computer.local.describe(&entry) {
                Ok(found) => {
                    look(&entry, &found, search);
                    if found.is_dir() {
                        waiting.push(entry);
                    }
                }
                Err(problem) => search.doubt_unless_missing(&entry, &problem),
            }
        }
    }
}

pub(super) fn has_ending(path: &Path, endings: &[&str]) -> bool {
    let name = path.file_name().unwrap_or_default().as_encoded_bytes();
    let mut endings = endings.iter();
    endings.any(|ending| name.len() > ending.len() && name.ends_with(ending.as_bytes()))
}

pub(super) fn is_link_to_nowhere(problem: &NotLocal) -> bool {
    matches!(problem, NotLocal::Missing | NotLocal::LeadsNowhere(_))
}
