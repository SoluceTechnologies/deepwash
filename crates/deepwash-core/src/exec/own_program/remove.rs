use std::io;
use std::path::{Path, PathBuf};

use super::install_source::Search;
use super::plan::{ONLY_WITHOUT_A_PROGRAM, plan_with, search_this_computer};
use super::{OwnProgram, OwnRemoval, OwnRemovalError};
use crate::exec::own_files::remove_empty_folder;
use crate::exec::{OwnFile, OwnFileKind, OwnerTools, remove_path};
use crate::model::CancelToken;
use crate::platform::Dirs;
use crate::run_lock::RunLock;
use crate::safety::Gate;

const NEEDED_BY_NO_PROGRAM: [OwnFileKind; 2] = [OwnFileKind::LastTotals, OwnFileKind::Working];
const STILL_THERE: &str = "the removal ended, but the program is still there";
const PROGRAM_STAYED: &str = "left alone, because the program is still there";
const CANCELLED: &str = "left alone, because the run was cancelled";

#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub place: PathBuf,
    pub problem: Option<String>,
}

pub fn remove_deepwash(
    shown: &OwnRemoval,
    dirs: &Dirs,
    gate: &Gate,
    tools: &OwnerTools,
    lock: RunLock,
    cancel: &CancelToken,
) -> Result<Vec<Step>, OwnRemovalError> {
    search_this_computer(gate, tools, cancel, |search| {
        remove_with(shown, dirs, search, lock, cancel)
    })
}

pub(super) fn remove_with(
    shown: &OwnRemoval,
    dirs: &Dirs,
    search: &Search,
    lock: RunLock,
    cancel: &CancelToken,
) -> Result<Vec<Step>, OwnRemovalError> {
    let now = plan_with(dirs, search, shown.keeps_settings)?;
    if now.program != shown.program || now.other_programs != shown.other_programs {
        return Err(OwnRemovalError::Changed);
    }
    check_rights(&shown.program, search.tools)?;
    let mut removing = Removing {
        shown,
        search,
        cancel,
        is_past_the_program: false,
        steps: Vec::new(),
    };
    removing.take_files(&NEEDED_BY_NO_PROGRAM);
    removing.take_empty_folder(dirs, &dirs.cache);
    if matches!(shown.program, OwnProgram::ByHand { .. }) {
        return Ok(removing.steps);
    }
    if let Err(reason) = removing.take_program() {
        removing.leave_files(&ONLY_WITHOUT_A_PROGRAM, reason);
        return Ok(removing.steps);
    }
    removing.is_past_the_program = true;
    removing.take_files(&[OwnFileKind::Settings, OwnFileKind::History]);
    removing.take_empty_folder(dirs, &dirs.config);
    removing.take_lock(lock);
    removing.take_empty_folder(dirs, &dirs.state);
    if let Some(folder) = dirs.state.parent() {
        removing.take_empty_folder(dirs, folder);
    }
    Ok(removing.steps)
}

fn check_rights(program: &OwnProgram, tools: &OwnerTools) -> Result<(), OwnRemovalError> {
    match program {
        OwnProgram::Package {
            needs_password: true,
            command,
            ..
        } => tools
            .test_sudo()
            .map_err(|cause| OwnRemovalError::NoRights {
                cause,
                command: command.clone(),
            }),
        _ => Ok(()),
    }
}

struct Removing<'a> {
    shown: &'a OwnRemoval,
    search: &'a Search<'a>,
    cancel: &'a CancelToken,
    is_past_the_program: bool,
    steps: Vec<Step>,
}

impl Removing<'_> {
    fn must_stop(&self) -> bool {
        self.cancel.is_cancelled() && !self.is_past_the_program
    }

    fn take_files(&mut self, kinds: &[OwnFileKind]) {
        for file in self.list(kinds) {
            let problem = if self.must_stop() {
                Some(CANCELLED.into())
            } else {
                self.take_file(file).err()
            };
            self.note(file.path(), problem);
        }
    }

    fn take_lock(&mut self, lock: RunLock) {
        let held = cfg!(unix).then_some(lock);
        self.take_files(&[OwnFileKind::Lock]);
        drop(held);
    }

    fn leave_files(&mut self, kinds: &[OwnFileKind], reason: &str) {
        for file in self.list(kinds) {
            self.note(file.path(), Some(reason.into()));
        }
    }

    fn list<'a>(&self, kinds: &[OwnFileKind]) -> Vec<&'a OwnFile>
    where
        Self: 'a,
    {
        let files = self.shown.files.iter();
        files.filter(|file| kinds.contains(&file.kind())).collect()
    }

    fn take_file(&self, file: &OwnFile) -> Result<(), String> {
        let cleared = self.search.gate.clear_own_file(file);
        let cleared = cleared.map_err(|refusal| refusal.to_string())?;
        remove_path(cleared).map_err(|error| error.to_string())
    }

    fn take_program(&mut self) -> Result<(), &'static str> {
        let file = self.shown.program.file().unwrap_or(Path::new(""));
        let taken = if self.must_stop() {
            Err(CANCELLED.into())
        } else {
            self.start_removal_of_the_program()
                .and_then(|()| check_is_gone(file))
        };
        let is_gone = taken.is_ok();
        self.note(file, taken.err());
        match is_gone {
            true => Ok(()),
            false if self.must_stop() => Err(CANCELLED),
            false => Err(PROGRAM_STAYED),
        }
    }

    fn start_removal_of_the_program(&self) -> Result<(), String> {
        match &self.shown.program {
            OwnProgram::Package { removal, .. } => {
                let given = removal.given.as_os_str();
                let run = self.search.tools.run_fixed(removal.command, given);
                run.map_err(|error| error.to_string())
            }
            OwnProgram::File { file, identity } => {
                let cleared = self.search.gate.clear_own_program(file, *identity);
                let cleared = cleared.map_err(|refusal| refusal.to_string())?;
                remove_path(cleared).map_err(|error| error.to_string())
            }
            OwnProgram::ByHand { what_to_do, .. } => Err(what_to_do.clone()),
        }
    }

    fn take_empty_folder(&mut self, dirs: &Dirs, folder: &Path) {
        if self.must_stop() || self.search.gate.check_own_folder(folder).is_err() {
            return;
        }
        if let Err(error) = remove_empty_folder(dirs, folder) {
            self.note(folder, Some(format!("the empty folder stays: {error}")));
        }
    }

    fn note(&mut self, place: &Path, problem: Option<String>) {
        self.steps.push(Step {
            place: place.to_path_buf(),
            problem,
        });
    }
}

fn check_is_gone(file: &Path) -> Result<(), String> {
    match file.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(STILL_THERE.into()),
    }
}
