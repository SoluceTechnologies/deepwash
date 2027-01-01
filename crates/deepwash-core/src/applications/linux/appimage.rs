use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::desktop_entries::{DesktopEntry, read_folder};
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::applications::machine::Machine;
use crate::applications::{Application, Installed, Locked, Source};
use crate::model::Size;
use crate::platform::{Kind, metadata};
use crate::sanitize::clean_text;

const USUAL_FOLDERS: [&str; 2] = ["Applications", ".local/bin"];
const ENTRIES: &str = ".local/share/applications";
const START_OF_A_PROGRAM: &[u8] = b"\x7fELF";
const PLACE_OF_THE_MARK: usize = 8;
const MARKS: [&[u8]; 2] = [b"AI\x01", b"AI\x02"];
const LENGTH_TO_READ: u64 = 11;

pub(super) fn list(machine: &Machine) -> Installed {
    let local = &machine.local;
    let mut installed = Installed::default();
    let entries = read_folder(local, &machine.home.join(ENTRIES));
    for why in entries.problems {
        installed.add_problem(Source::AppImage, why);
    }
    let mut candidates: Vec<(PathBuf, Option<&DesktopEntry>)> = Vec::new();
    for entry in &entries.visible {
        let programs = entry.programs.iter().cloned();
        candidates.extend(programs.map(|program| (program, Some(entry))));
    }
    for folder in USUAL_FOLDERS.map(|folder| machine.home.join(folder)) {
        match local.list_folder(&folder) {
            Ok(files) => candidates.extend(files.into_iter().map(|file| (file, None))),
            Err(problem) => add_reason(&mut installed, &problem, &folder),
        }
    }
    let mut known = HashMap::new();
    for (file, entry) in candidates {
        match find_image(local, &file) {
            Ok(Some(image)) => {
                known.entry(image).or_insert(entry);
            }
            Ok(None) => {}
            Err(problem) => add_reason(&mut installed, &problem, &file),
        }
    }
    let images = known.into_iter();
    installed.applications = images.map(|(file, entry)| describe(file, entry)).collect();
    installed
}

fn add_reason(installed: &mut Installed, problem: &NotLocal, path: &Path) {
    if let Some(why) = problem.explain(path) {
        installed.add_problem(Source::AppImage, why);
    }
}

fn find_image(local: &LocalPaths, file: &Path) -> Result<Option<PathBuf>, NotLocal> {
    let file = local.resolve(file)?;
    if metadata(&file)?.kind != Kind::File {
        return Ok(None);
    }
    let start = local.read_start(&file, LENGTH_TO_READ)?;
    Ok(is_an_appimage(&start).then_some(file))
}

pub(super) fn is_an_appimage(start: &[u8]) -> bool {
    let mark = start.get(PLACE_OF_THE_MARK..);
    start.starts_with(START_OF_A_PROGRAM) && mark.is_some_and(|mark| MARKS.contains(&mark))
}

fn describe(file: PathBuf, entry: Option<&DesktopEntry>) -> Application {
    let name = entry.and_then(|entry| entry.name.clone());
    let name = name.unwrap_or_else(|| clean_text(file.file_stem().unwrap_or(file.as_os_str())));
    let found = metadata(&file).ok();
    let bytes = found.as_ref().and_then(|found| found.allocated);
    let is_mine = found.is_some_and(|found| found.owner_is_me == Some(true));
    Application {
        size: bytes.map_or(Size::Unknown, Size::Exact),
        place: Some(file),
        locked: (!is_mine).then_some(Locked::OtherOwner),
        ..Application::new(Source::AppImage, name)
    }
}
