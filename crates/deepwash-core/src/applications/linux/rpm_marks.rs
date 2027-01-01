use std::path::{Path, PathBuf};

use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::{Marking, Source};
use crate::safety::fits;

const DNF_FOLDERS: [&str; 2] = ["etc/dnf/protected.d", "etc/yum/protected.d"];
const DNF_ENDING: &str = "conf";
const ZYPP_FILE: &str = "etc/zypp/systemCheck";
const ZYPP_FOLDER: &str = "etc/zypp/systemCheck.d";
const ZYPP_ENDING: &str = "check";
const ZYPP_MARK: &str = "requires:";
const LARGEST_FILE: u64 = 1_000_000;
const START_OF_A_REMARK: char = '#';
const MARKED: &str = "its package manager protects it";

pub(super) struct Marks {
    needed: Option<Vec<String>>,
}

pub(super) fn read_marks(machine: &Machine, source: Source) -> Marks {
    let needed = if source == Source::Zypper {
        read_zypp(machine)
    } else {
        read_dnf(machine)
    };
    Marks {
        needed: needed.ok().filter(|names| !names.is_empty()),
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

fn read_dnf(machine: &Machine) -> Result<Vec<String>, NotLocal> {
    let mut names = Vec::new();
    for folder in DNF_FOLDERS {
        for file in list_files(machine, folder, DNF_ENDING)? {
            names.extend(read_lines(machine, &file)?);
        }
    }
    Ok(names)
}

fn read_zypp(machine: &Machine) -> Result<Vec<String>, NotLocal> {
    let mut lines = read_lines(machine, &machine.root.join(ZYPP_FILE))?;
    for file in list_files(machine, ZYPP_FOLDER, ZYPP_ENDING)? {
        lines.extend(read_lines(machine, &file)?);
    }
    let names = lines.iter().filter_map(|line| line.strip_prefix(ZYPP_MARK));
    Ok(names.map(|name| name.trim().to_string()).collect())
}

fn list_files(machine: &Machine, folder: &str, ending: &str) -> Result<Vec<PathBuf>, NotLocal> {
    match machine.local.list_folder(&machine.root.join(folder)) {
        Ok(mut files) => {
            files.retain(|file| file.extension().is_some_and(|found| found == ending));
            Ok(files)
        }
        Err(NotLocal::Missing) => Ok(Vec::new()),
        Err(problem) => Err(problem),
    }
}

fn read_lines(machine: &Machine, file: &Path) -> Result<Vec<String>, NotLocal> {
    let content = machine.local.read_start(file, LARGEST_FILE)?;
    let content = String::from_utf8_lossy(&content);
    let lines = content.lines().map(str::trim);
    let names = lines.filter(|line| !line.is_empty() && !line.starts_with(START_OF_A_REMARK));
    Ok(names.map(str::to_string).collect())
}
