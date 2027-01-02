use std::path::{Path, PathBuf};

use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::{Marking, Source};
use crate::safety::fits;

const DNF_SETTINGS: &str = "etc/dnf/dnf.conf";
const DNF_KEY: &str = "protected_packages";
const DNF_FOLDERS: [&str; 2] = ["etc/dnf/protected.d", "etc/yum/protected.d"];
const DNF_ENDING: &str = "conf";
const START_OF_A_LIST_OF_FILES: &str = "glob:";
const ZYPP_FILE: &str = "etc/zypp/systemCheck";
const ZYPP_FOLDER: &str = "etc/zypp/systemCheck.d";
const ZYPP_ENDING: &str = "check";
const ZYPP_MARK: &str = "requires:";
const PACMAN_SETTINGS: &str = "etc/pacman.conf";
const PACMAN_GROUP: &str = "[options]";
const PACMAN_KEY: &str = "HoldPkg";
const PACMAN_OTHER_FILE: &str = "Include";
const LARGEST_FILE: u64 = 1_000_000;
const START_OF_A_REMARK: char = '#';
const MARKED: &str = "its package manager protects it";

#[derive(Debug)]
struct NotUnderstood;

impl From<NotLocal> for NotUnderstood {
    fn from(_: NotLocal) -> Self {
        Self
    }
}

type Names = Result<Vec<String>, NotUnderstood>;

pub(super) struct Marks {
    needed: Option<Vec<String>>,
}

pub(super) fn read_marks(machine: &Machine, source: Source) -> Marks {
    let needed = match source {
        Source::Zypper => read_zypp(machine),
        Source::Pacman => read_pacman(machine),
        _ => read_dnf(machine),
    };
    let may_be_empty = source == Source::Pacman;
    Marks {
        needed: needed
            .ok()
            .filter(|names| may_be_empty || !names.is_empty()),
    }
}

impl Marks {
    pub fn find(&self, package: &str) -> Marking {
        match &self.needed {
            None => Marking::Unknown,
            Some(names) if names.iter().any(|name| fits(name, package)) => Marking::Needed(MARKED),
            Some(_) => Marking::Ordinary,
        }
    }
}

fn read_dnf(machine: &Machine) -> Names {
    let mut names = Vec::new();
    for folder in DNF_FOLDERS {
        for file in list_files(machine, &machine.root.join(folder), DNF_ENDING)? {
            names.extend(read_lines(machine, &file)?);
        }
    }
    for value in read_dnf_key(machine)? {
        match value.strip_prefix(START_OF_A_LIST_OF_FILES) {
            None => names.push(value),
            Some(files) => names.extend(read_listed_files(machine, files)?),
        }
    }
    Ok(names)
}

fn read_dnf_key(machine: &Machine) -> Names {
    let lines = match machine
        .local
        .read_start(&machine.root.join(DNF_SETTINGS), LARGEST_FILE)
    {
        Ok(content) => String::from_utf8_lossy(&content).into_owned(),
        Err(NotLocal::Missing) => return Ok(Vec::new()),
        Err(problem) => return Err(problem.into()),
    };
    let mut values = Vec::new();
    let mut is_the_key = false;
    for line in lines.lines() {
        let goes_on = line.starts_with(char::is_whitespace);
        let value = match line.split_once('=') {
            _ if goes_on => line,
            Some((key, value)) if key.trim() == DNF_KEY => {
                is_the_key = true;
                value
            }
            _ => {
                is_the_key = false;
                continue;
            }
        };
        if is_the_key {
            let names = value.split(|letter: char| letter.is_whitespace() || letter == ',');
            values.extend(names.filter(|name| !name.is_empty()).map(str::to_string));
        }
    }
    Ok(values)
}

fn read_listed_files(machine: &Machine, files: &str) -> Names {
    let (folder, name) = files.rsplit_once('/').ok_or(NotUnderstood)?;
    let ending = name.strip_prefix("*.").ok_or(NotUnderstood)?;
    if folder.contains(['*', '?', '[']) || ending.contains(['*', '?', '[']) {
        return Err(NotUnderstood);
    }
    let folder = machine.root.join(folder.trim_start_matches('/'));
    let mut names = Vec::new();
    for file in list_files(machine, &folder, ending)? {
        names.extend(read_lines(machine, &file)?);
    }
    Ok(names)
}

fn read_zypp(machine: &Machine) -> Names {
    let mut lines = read_lines(machine, &machine.root.join(ZYPP_FILE))?;
    for file in list_files(machine, &machine.root.join(ZYPP_FOLDER), ZYPP_ENDING)? {
        lines.extend(read_lines(machine, &file)?);
    }
    let names = lines.iter().filter_map(|line| line.strip_prefix(ZYPP_MARK));
    Ok(names.map(|name| name.trim().to_string()).collect())
}

fn read_pacman(machine: &Machine) -> Names {
    let lines = read_lines(machine, &machine.root.join(PACMAN_SETTINGS))?;
    let options = lines
        .iter()
        .skip_while(|line| *line != PACMAN_GROUP)
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    let mut names = Vec::new();
    for (key, value) in options.filter_map(|line| line.split_once('=')) {
        match key.trim() {
            PACMAN_KEY => names.extend(value.split_whitespace().map(str::to_string)),
            PACMAN_OTHER_FILE => return Err(NotUnderstood),
            _ => {}
        }
    }
    Ok(names)
}

fn list_files(
    machine: &Machine,
    folder: &Path,
    ending: &str,
) -> Result<Vec<PathBuf>, NotUnderstood> {
    match machine.local.list_folder(folder) {
        Ok(mut files) => {
            files.retain(|file| file.extension().is_some_and(|found| found == ending));
            Ok(files)
        }
        Err(NotLocal::Missing) => Ok(Vec::new()),
        Err(problem) => Err(problem.into()),
    }
}

fn read_lines(machine: &Machine, file: &Path) -> Names {
    let content = machine.local.read_start(file, LARGEST_FILE)?;
    let content = String::from_utf8_lossy(&content);
    let lines = content.lines().map(str::trim);
    let names = lines.filter(|line| !line.is_empty() && !line.starts_with(START_OF_A_REMARK));
    Ok(names.map(str::to_string).collect())
}
