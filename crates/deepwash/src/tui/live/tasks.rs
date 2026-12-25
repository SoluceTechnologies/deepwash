use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use deepwash_core::config::{add_keep, locate_config_file};
use deepwash_core::exec::Report;
use deepwash_core::journal::history;
use deepwash_core::model::{CancelToken, Size, Tool};
use deepwash_core::platform::{Dirs, free_space};
use deepwash_core::providers::docker::Engine;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{LastTotals, load_totals, save_totals};

use super::reporter::Reporter;
use crate::cli::ItemChoice;
use crate::commands::{SearchArguments, open_engine_search, open_project_search};
use crate::exit::Failure;
use crate::run::{Removal, Work, open_journal, remove, take_lock};
use crate::session::Session;
use crate::tui::history::ReadHistory;
use crate::tui::message::{Approved, NotStarted, Scanned};
use crate::tui::overview::DiskNews;

pub struct Tasks {
    pub arguments: SearchArguments,
    pub engines: Mutex<Vec<Engine>>,
    pub keeps_totals: bool,
    pub saving: Mutex<()>,
}

impl Tasks {
    pub fn scan(
        &self,
        reporter: &mut Reporter,
        is_first: bool,
        cancel: &CancelToken,
    ) -> Result<Scanned, Failure> {
        let tool = reporter.tool;
        let choice = if is_first {
            self.arguments.find_choice(tool).clone()
        } else {
            ItemChoice::default()
        };
        let (engines, findings) = self.arguments.search(tool, &choice, reporter, cancel)?;
        if tool == Tool::Docker {
            *self.engines.lock().unwrap_or_else(PoisonError::into_inner) = engines;
        }
        Ok(Scanned::from(findings))
    }

    pub fn read_disk(&self) -> DiskNews {
        let Ok(dirs) = Dirs::from_env() else {
            return DiskNews::default();
        };
        DiskNews {
            last_totals: if self.keeps_totals {
                load_totals(&dirs)
            } else {
                Vec::new()
            },
            free_space: free_space(&dirs.home).ok(),
        }
    }

    pub fn save_total(&self, tool: Tool, size: Size) {
        self.replace_total(tool, Some(size));
    }

    pub fn forget_total(&self, tool: Tool) {
        self.replace_total(tool, None);
    }

    fn replace_total(&self, tool: Tool, size: Option<Size>) {
        if !self.keeps_totals {
            return;
        }
        let Ok(dirs) = Dirs::from_env() else {
            return;
        };
        let _alone = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut totals = load_totals(&dirs);
        totals.retain(|total| total.tool != tool);
        let at = SystemTime::now();
        totals.extend(size.map(|size| LastTotals { tool, size, at }));
        let _ = save_totals(&dirs, &totals);
    }

    pub fn remove(
        &self,
        approved: &Approved,
        reporter: &mut Reporter,
        cancel: &CancelToken,
    ) -> Result<Report, NotStarted> {
        if approved.tool == Tool::Docker {
            let (session, search) =
                open_engine_search(&self.arguments.docker).map_err(NotStarted::Refused)?;
            let engines = self.engines.lock().unwrap_or_else(PoisonError::into_inner);
            let work = Work::Engines(search);
            return remove_approved(&work, &session, &engines, approved, reporter, cancel);
        }
        let (session, search) =
            open_project_search(&self.arguments.purge, cancel).map_err(NotStarted::Refused)?;
        let work = search.describe_work();
        remove_approved(&work, &session, &[], approved, reporter, cancel)
    }
}

fn remove_approved(
    work: &Work,
    session: &Session,
    engines: &[Engine],
    approved: &Approved,
    reporter: &mut Reporter,
    cancel: &CancelToken,
) -> Result<Report, NotStarted> {
    let taken = take_lock(&session.dirs, true).map_err(NotStarted::Refused)?;
    let mut opened =
        open_journal(&session.dirs, &taken, true, true).map_err(NotStarted::Refused)?;
    if let Some(problem) = opened.problem.take()
        && !approved.goes_on_without_journal
    {
        return Err(NotStarted::WouldNotBeWrittenDown(problem));
    }
    let removal = Removal {
        session,
        cancel,
        journal: &mut opened.journal,
        goes_on_without_journal: approved.goes_on_without_journal,
        observer: reporter,
    };
    let done = remove(work, &approved.findings, engines, removal);
    done.map(|done| done.report).map_err(NotStarted::Refused)
}

pub fn read_history() -> Result<ReadHistory, String> {
    let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
    let history = history(&dirs).map_err(|error| clean_text(error.to_string().as_ref()))?;
    Ok(ReadHistory::from(history))
}

pub fn keep(path: &Path) -> Result<PathBuf, String> {
    let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
    add_keep(&dirs, path).map_err(|error| error.to_string())?;
    Ok(locate_config_file(&dirs))
}
