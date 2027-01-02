use std::env;

use super::install_source::Search;
use super::{OwnProgram, OwnRemovalError};
use crate::config::load;
use crate::exec::own_files::list_own_files;
use crate::exec::{OwnFile, OwnFileKind, OwnerTools, Staying, ask};
use crate::model::CancelToken;
use crate::platform::Dirs;
use crate::safety::{Gate, System};

const KEPT_ON_REQUEST: &str = "--keep-settings keeps it";

#[derive(Debug, PartialEq, Eq)]
pub struct OwnRemoval {
    pub files: Vec<OwnFile>,
    pub staying: Vec<Staying>,
    pub program: OwnProgram,
    pub(super) keeps_settings: bool,
}

pub fn plan_own_removal(
    dirs: &Dirs,
    tools: &OwnerTools,
    keeps_settings: bool,
    cancel: &CancelToken,
) -> Result<OwnRemoval, OwnRemovalError> {
    search_this_computer(dirs, tools, cancel, |search| {
        plan_with(dirs, search, keeps_settings)
    })
}

pub(super) fn search_this_computer<Found>(
    dirs: &Dirs,
    tools: &OwnerTools,
    cancel: &CancelToken,
    work: impl FnOnce(&Search) -> Result<Found, OwnRemovalError>,
) -> Result<Found, OwnRemovalError> {
    work(&Search {
        running: env::current_exe(),
        system: System::CURRENT,
        gate: &Gate::new(dirs, &load(dirs))?,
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
    Ok(OwnRemoval {
        files,
        staying: found.staying,
        program,
        keeps_settings,
    })
}
