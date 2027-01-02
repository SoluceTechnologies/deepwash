use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use deepwash_core::config::{add_keep, locate_config_file};
use deepwash_core::exec::{OwnerTools, Report};
use deepwash_core::journal::history;
use deepwash_core::model::{CancelToken, Size, Tool};
use deepwash_core::platform::{Dirs, free_space, total_space};
use deepwash_core::providers::docker::Engine;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{LastTotals, load_totals, remember_total};

use super::reporter::Reporter;
use crate::cli::ItemChoice;
use crate::commands::{SearchArguments, open_trashing};
use crate::exit::Failure;
use crate::run::{Done, Removal, Work, open_journal, remove, remove_folders, take_lock};
use crate::session::Session;
use crate::tui::history::ReadHistory;
use crate::tui::message::{Approved, NotStarted, Scanned};
use crate::tui::overview::DiskNews;

pub struct Tasks {
    pub arguments: SearchArguments,
    pub engines: Mutex<Vec<Engine>>,
    pub keeps_totals: bool,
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
            self.arguments.read_choice(tool)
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
            total_space: total_space(&dirs.home).ok(),
        }
    }

    pub fn save_total(&self, tool: Tool, size: Size) {
        if !self.keeps_totals {
            return;
        }
        let at = SystemTime::now();
        if let Ok(dirs) = Dirs::from_env() {
            let _ = remember_total(&dirs, LastTotals { tool, size, at });
        }
    }

    pub fn remove(
        &self,
        approved: &Approved,
        owner_tools: &OwnerTools,
        reporter: &mut Reporter,
        cancel: &CancelToken,
    ) -> Result<Report, NotStarted> {
        let tools = (owner_tools, cancel);
        let findings = &approved.findings;
        match approved.tool {
            Tool::Analyze => {
                let (session, guard) = open_trashing(&approved.marked, cancel)?;
                remove_approved(approved, &session, tools, reporter, |mut removal| {
                    remove_folders(Tool::Analyze, &guard, findings, &mut removal)
                })
            }
            Tool::Clean
            | Tool::Docker
            | Tool::Purge
            | Tool::Installer
            | Tool::Uninstall
            | Tool::Optimize => {
                let engines = self.engines.lock().unwrap_or_else(PoisonError::into_inner);
                let start = |session: &Session, work: &Work| {
                    remove_approved(approved, session, tools, reporter, |removal| {
                        remove(work, findings, &engines, removal)
                    })
                };
                self.arguments.open(approved.tool, cancel, start)?
            }
        }
    }
}

fn remove_approved(
    approved: &Approved,
    session: &Session,
    (owner_tools, cancel): (&OwnerTools, &CancelToken),
    reporter: &mut Reporter,
    remove: impl FnOnce(Removal) -> Result<Done, Failure>,
) -> Result<Report, NotStarted> {
    let taken = take_lock(&session.dirs, true)?;
    let mut opened = open_journal(&session.dirs, &taken, true, true)?;
    if let Some(problem) = opened.problem.take()
        && !approved.goes_on_without_journal
    {
        return Err(NotStarted::WouldNotBeWrittenDown(problem));
    }
    let done = remove(Removal {
        session,
        cancel,
        journal: &mut opened.journal,
        goes_on_without_journal: approved.goes_on_without_journal,
        observer: reporter,
        owner_tools,
    })?;
    Ok(done.report)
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
