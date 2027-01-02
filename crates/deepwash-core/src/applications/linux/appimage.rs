use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::desktop_entries::{DesktopEntry, read_folder};
use super::packages::Survey;
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::applications::machine::Machine;
use crate::applications::{Application, Installed, Locked, Source};
use crate::model::Size;
use crate::platform::{Kind, metadata};
use crate::sanitize::clean_text;

const OWN_COMMANDS: &str = ".local/bin";
const USUAL_FOLDERS: [&str; 2] = ["Applications", OWN_COMMANDS];
const ENTRIES: &str = ".local/share/applications";
const START_OF_A_PROGRAM: &[u8] = b"\x7fELF";
const PLACE_OF_THE_MARK: usize = 8;
const MARKS: [&[u8]; 2] = [b"AI\x01", b"AI\x02"];
const LENGTH_TO_READ: u64 = 11;
const PROGRAM_THAT_STARTS_ANOTHER: &str = "env";

pub(super) fn list(machine: &Machine, survey: &Survey) -> Installed {
    let mut search = Search {
        command_folders: [
            machine.home.join(OWN_COMMANDS),
            machine.root.join("usr/local/bin"),
            machine.root.join("usr/bin"),
        ],
        local: &machine.local,
        images: HashMap::new(),
        installed: Installed::default(),
    };
    let own = read_folder(&machine.local, &machine.home.join(ENTRIES));
    for why in own.problems {
        search.installed.add_problem(Source::DesktopEntry, why);
    }
    for entry in own.visible.iter().chain(survey.list_unowned_entries()) {
        search.look_behind(entry);
    }
    for folder in USUAL_FOLDERS.map(|folder| machine.home.join(folder)) {
        match machine.local.list_folder(&folder) {
            Ok(files) => files.iter().for_each(|file| {
                search.is_an_image(file, None);
            }),
            Err(problem) => search.add_reason(&problem, &folder),
        }
    }
    let images = search.images.into_iter();
    let images = images.map(|(file, name)| describe_image(file, name));
    search.installed.applications.extend(images);
    search.installed
}

struct Search<'a> {
    command_folders: [PathBuf; 3],
    local: &'a LocalPaths,
    images: HashMap<PathBuf, Option<String>>,
    installed: Installed,
}

impl Search<'_> {
    fn look_behind(&mut self, entry: &DesktopEntry) {
        let (images, mut places): (Vec<PathBuf>, Vec<PathBuf>) = entry
            .programs
            .iter()
            .filter(|program| !program.ends_with(PROGRAM_THAT_STARTS_ANOTHER))
            .cloned()
            .partition(|program| self.is_an_image(program, entry.name.as_deref()));
        let command = entry.command.as_deref();
        if images.is_empty() && places.is_empty() {
            match command.and_then(|command| self.find_command(command)) {
                Some(program) => places.push(program),
                None => self.add_entry(entry, None),
            }
        }
        for place in places {
            self.add_entry(entry, Some(place));
        }
    }

    fn add_entry(&mut self, entry: &DesktopEntry, place: Option<PathBuf>) {
        let name = entry.name.clone();
        let name = name.unwrap_or_else(|| write_stem(&entry.file));
        self.installed.others.push(Application {
            place,
            locked: Some(Locked::NoUninstaller),
            ..Application::new(Source::DesktopEntry, name)
        });
    }

    fn find_command(&self, command: &str) -> Option<PathBuf> {
        let files = self
            .command_folders
            .iter()
            .map(|folder| folder.join(command));
        let mut real_files = files.filter_map(|file| self.local.resolve(&file).ok());
        real_files.next()
    }

    fn is_an_image(&mut self, file: &Path, name: Option<&str>) -> bool {
        match find_image(self.local, file) {
            Ok(Some(image)) => {
                let known_name = self.images.entry(image).or_default();
                if known_name.is_none() {
                    *known_name = name.map(str::to_string);
                }
                true
            }
            Ok(None) => false,
            Err(problem) => {
                self.add_reason(&problem, file);
                false
            }
        }
    }

    fn add_reason(&mut self, problem: &NotLocal, path: &Path) {
        if let Some(why) = problem.explain(path) {
            self.installed.add_problem(Source::AppImage, why);
        }
    }
}

fn find_image(local: &LocalPaths, file: &Path) -> Result<Option<PathBuf>, NotLocal> {
    let file = local.resolve(file)?;
    if metadata(&file)?.kind != Kind::File {
        return Ok(None);
    }
    let start = local.read_start(&file, LENGTH_TO_READ)?;
    let mark = start.get(PLACE_OF_THE_MARK..);
    let is_marked = mark.is_some_and(|mark| MARKS.contains(&mark));
    Ok((start.starts_with(START_OF_A_PROGRAM) && is_marked).then_some(file))
}

fn describe_image(file: PathBuf, name: Option<String>) -> Application {
    let name = name.unwrap_or_else(|| write_stem(&file));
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

fn write_stem(file: &Path) -> String {
    clean_text(file.file_stem().unwrap_or(file.as_os_str()))
}
