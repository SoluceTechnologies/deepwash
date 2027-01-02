use std::path::{Path, PathBuf};

use super::install_source::Search;
use super::plan::{plan_with, search_this_computer};
use super::{OwnProgram, OwnRemoval, OwnRemovalError};
use crate::exec::own_files::remove_empty_folder;
use crate::exec::{OwnFile, OwnFileKind, OwnerTools, remove_path};
use crate::model::CancelToken;
use crate::platform::Dirs;
use crate::run_lock::RunLock;

const BEFORE_THE_PROGRAM: [OwnFileKind; 2] = [OwnFileKind::Settings, OwnFileKind::LastTotals];
const AFTER_THE_PROGRAM: [OwnFileKind; 2] = [OwnFileKind::Working, OwnFileKind::History];
const STILL_THERE: &str = "the command ended, but the program is still there";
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
    tools: &OwnerTools,
    lock: RunLock,
    cancel: &CancelToken,
) -> Result<Vec<Step>, OwnRemovalError> {
    search_this_computer(dirs, tools, cancel, |search| {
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
    if plan_with(dirs, search, shown.keeps_settings)?.program != shown.program {
        return Err(OwnRemovalError::Changed);
    }
    check_rights(&shown.program, search.tools)?;
    let mut removing = Removing {
        shown,
        search,
        cancel,
        steps: Vec::new(),
    };
    removing.take_files(&BEFORE_THE_PROGRAM);
    removing.take_empty_folder(dirs, &dirs.config);
    removing.take_empty_folder(dirs, &dirs.cache);
    if let Err(reason) = removing.take_program() {
        removing.leave_files(&AFTER_THE_PROGRAM, reason);
        removing.leave_files(&[OwnFileKind::Lock], reason);
        return Ok(removing.steps);
    }
    removing.take_files(&AFTER_THE_PROGRAM);
    drop(lock);
    removing.take_files(&[OwnFileKind::Lock]);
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
    steps: Vec<Step>,
}

impl Removing<'_> {
    fn take_files(&mut self, kinds: &[OwnFileKind]) {
        for file in self.list(kinds) {
            let problem = if self.cancel.is_cancelled() {
                Some(CANCELLED.into())
            } else {
                self.take_file(file).err()
            };
            self.note(file.path(), problem);
        }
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
        let (file, taken) = match &self.shown.program {
            OwnProgram::ByHand { .. } => return Ok(()),
            OwnProgram::Package { file, .. } | OwnProgram::File { file, .. }
                if self.cancel.is_cancelled() =>
            {
                (file, Err(CANCELLED.to_string()))
            }
            OwnProgram::Package { file, removal, .. } => {
                let given = removal.given.as_os_str();
                let run = self.search.tools.run_fixed(removal.command, given);
                let run = run.map_err(|error| error.to_string());
                let is_gone = || file.symlink_metadata().is_err();
                (
                    file,
                    run.and_then(|()| is_gone().then_some(()).ok_or(STILL_THERE.into())),
                )
            }
            OwnProgram::File { file, identity } => {
                let cleared = self.search.gate.clear_own_program(file, *identity);
                let cleared = cleared.map_err(|refusal| refusal.to_string());
                let taken = cleared
                    .and_then(|cleared| remove_path(cleared).map_err(|error| error.to_string()));
                (file, taken)
            }
        };
        let is_gone = taken.is_ok();
        self.note(file, taken.err());
        match is_gone {
            true => Ok(()),
            false if self.cancel.is_cancelled() => Err(CANCELLED),
            false => Err(PROGRAM_STAYED),
        }
    }

    fn take_empty_folder(&mut self, dirs: &Dirs, folder: &Path) {
        if self.cancel.is_cancelled() || self.search.gate.check_own_folder(folder).is_err() {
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
