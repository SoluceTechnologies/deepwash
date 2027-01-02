use std::env;
use std::path::PathBuf;

use super::neighbours::{find_neighbours, list_files_of_the_repository};
use super::records::find_formula_of_homebrew;
use super::search::Search;
use super::{OwnProgram, OwnRemovalError};
use crate::exec::own_files::list_own_files;
use crate::exec::{OwnFile, OwnFileKind, OwnerTools, Staying, ask};
use crate::model::CancelToken;
use crate::platform::Dirs;
use crate::safety::{Gate, System};
use crate::sanitize::clean_text;

pub(super) const ONLY_WITHOUT_A_PROGRAM: [OwnFileKind; 3] = [
    OwnFileKind::Settings,
    OwnFileKind::History,
    OwnFileKind::Lock,
];
const KEPT_ON_REQUEST: &str = "--keep-settings keeps it";
const NEEDED_BY_THE_PROGRAM: &str = "it stays as long as the program does, which needs it";

#[derive(Debug, PartialEq, Eq)]
pub struct OwnRemoval {
    pub files: Vec<OwnFile>,
    pub staying: Vec<Staying>,
    pub program: OwnProgram,
    pub other_programs: Vec<PathBuf>,
    pub only_without_a_program: Vec<PathBuf>,
    pub(super) keeps_settings: bool,
}

impl OwnRemoval {
    pub fn has_nothing_to_remove(&self) -> bool {
        self.files.is_empty() && matches!(self.program, OwnProgram::ByHand { .. })
    }

    pub fn leaves_a_program(&self) -> bool {
        matches!(self.program, OwnProgram::ByHand { .. }) || !self.other_programs.is_empty()
    }
}

pub fn plan_own_removal(
    dirs: &Dirs,
    gate: &Gate,
    tools: &OwnerTools,
    keeps_settings: bool,
    cancel: &CancelToken,
) -> Result<OwnRemoval, OwnRemovalError> {
    search_this_computer(gate, tools, cancel, |search| {
        plan_with(dirs, search, keeps_settings)
    })
}

pub(super) fn search_this_computer<Found>(
    gate: &Gate,
    tools: &OwnerTools,
    cancel: &CancelToken,
    work: impl FnOnce(&Search) -> Found,
) -> Found {
    work(&Search {
        running: env::current_exe(),
        system: System::CURRENT,
        gate,
        tools,
        ask: &|question, files| ask(question, files, cancel),
    })
}

pub(super) fn plan_with(
    dirs: &Dirs,
    search: &Search,
    keeps_settings: bool,
) -> Result<OwnRemoval, OwnRemovalError> {
    let program = search.find()?;
    let mut found = list_own_files(dirs);
    let mut files = Vec::new();
    for file in std::mem::take(&mut found.files) {
        let refusal = if keeps_settings && file.kind() == OwnFileKind::Settings {
            Some(KEPT_ON_REQUEST.to_string())
        } else {
            let cleared = search.gate.clear_own_file(&file);
            cleared.err().map(|refusal| refusal.to_string())
        };
        match refusal {
            Some(reason) => found.stay(file.path(), reason),
            None => files.push(file),
        }
    }
    let neighbours = find_neighbours(search.tools, &dirs.home, program.file());
    let is_from_homebrew = program.file().and_then(find_formula_of_homebrew).is_some();
    let mut plan = OwnRemoval {
        only_without_a_program: list_what_a_program_needs(&files, &found.staying),
        files,
        staying: found.staying,
        program,
        other_programs: neighbours.others,
        keeps_settings,
    };
    plan.leave_what_a_program_needs();
    if !is_from_homebrew {
        plan.staying.extend(neighbours.links_to_the_program);
    }
    if search.system == System::Linux {
        plan.staying
            .extend(list_files_of_the_repository(search.tools));
    }
    Ok(plan)
}

impl OwnRemoval {
    fn leave_what_a_program_needs(&mut self) {
        let reason = match self.other_programs.first() {
            _ if matches!(self.program, OwnProgram::ByHand { .. }) => NEEDED_BY_THE_PROGRAM.into(),
            Some(other) => {
                let other = clean_text(other.as_os_str());
                format!("'{other}' may be another Deepwash, which needs it")
            }
            None => return,
        };
        let needed = |file: &mut OwnFile| ONLY_WITHOUT_A_PROGRAM.contains(&file.kind());
        let needed = self.files.extract_if(.., needed);
        self.staying.extend(needed.map(|file| Staying {
            path: file.path().to_path_buf(),
            reason: reason.clone(),
        }));
    }
}

fn list_what_a_program_needs(files: &[OwnFile], staying: &[Staying]) -> Vec<PathBuf> {
    let needed = files.iter();
    let needed = needed.filter(|file| ONLY_WITHOUT_A_PROGRAM.contains(&file.kind()));
    let places = needed.map(|file| {
        let folder = file.folder();
        let holds_more = staying.iter().any(|other| other.path.starts_with(folder));
        let place = if holds_more { file.path() } else { folder };
        place.to_path_buf()
    });
    let mut places: Vec<PathBuf> = places.collect();
    places.sort();
    places.dedup();
    places
}
