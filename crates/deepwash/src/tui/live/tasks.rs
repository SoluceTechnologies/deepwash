use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use deepwash_core::config::{add_keep, locate_config_file};
use deepwash_core::exec::Report;
use deepwash_core::model::{CancelToken, Filters, Ticks, Tool};
use deepwash_core::platform::Dirs;
use deepwash_core::providers::docker::Engine;
use deepwash_core::safety::mark_refused_items;

use super::reporter::Reporter;
use crate::cli::{DockerArgs, ItemChoice, PurgeArgs};
use crate::commands::{open_engine_search, open_project_search};
use crate::exit::Failure;
use crate::run::{Findings, Removal, Work, choose, open_journal, remove, scan, take_lock};
use crate::session::Session;
use crate::tui::message::{Approved, NotStarted, Scanned};
use crate::tui::text;

pub struct Tasks {
    pub purge: PurgeArgs,
    pub docker: DockerArgs,
    pub engines: Mutex<Vec<Engine>>,
}

impl Tasks {
    pub fn scan(
        &self,
        reporter: &mut Reporter,
        is_first: bool,
        cancel: &CancelToken,
    ) -> Result<Scanned, Failure> {
        let choice = match reporter.tool {
            Tool::Docker => &self.docker.choice,
            _ => &self.purge.choice,
        };
        let filters = choice.read_filters();
        let choice = if is_first {
            choice.clone()
        } else {
            ItemChoice::default()
        };
        if reporter.tool == Tool::Docker {
            let (session, search) = open_engine_search(&self.docker)?;
            let work = Work::Engines(search);
            let (engines, scanned) =
                find_items(&work, &session, &choice, filters, reporter, cancel)?;
            *self.engines.lock().unwrap_or_else(PoisonError::into_inner) = engines;
            return Ok(scanned);
        }
        let (session, search) = open_project_search(&self.purge, cancel)?;
        let work = search.describe_work();
        find_items(&work, &session, &choice, filters, reporter, cancel).map(|(_, scanned)| scanned)
    }

    pub fn remove(
        &self,
        approved: &Approved,
        reporter: &mut Reporter,
        cancel: &CancelToken,
    ) -> Result<Report, NotStarted> {
        if approved.tool == Tool::Docker {
            let (session, search) =
                open_engine_search(&self.docker).map_err(NotStarted::Refused)?;
            let engines = self.engines.lock().unwrap_or_else(PoisonError::into_inner);
            let work = Work::Engines(search);
            return remove_approved(&work, &session, &engines, approved, reporter, cancel);
        }
        let (session, search) =
            open_project_search(&self.purge, cancel).map_err(NotStarted::Refused)?;
        let work = search.describe_work();
        remove_approved(&work, &session, &[], approved, reporter, cancel)
    }
}

fn find_items(
    work: &Work,
    session: &Session,
    choice: &ItemChoice,
    filters: Filters,
    reporter: &mut Reporter,
    cancel: &CancelToken,
) -> Result<(Vec<Engine>, Scanned), Failure> {
    let mut findings = Findings {
        warnings: session.loaded.warnings.clone(),
        ..Findings::default()
    };
    let engines = scan(work, false, cancel, reporter, &mut findings)?;
    if let Err(error) = mark_refused_items(&mut findings.plan, &session.dirs, &session.loaded) {
        let warning = text::say_nothing_can_be_removed(&error.to_string());
        findings.warnings.insert(0, warning);
    }
    choose(&mut findings, choice, filters, false)?;
    let ticks = Ticks::read(&findings.plan, &findings.selection);
    Ok((engines, Scanned { findings, ticks }))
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

pub fn keep(path: &Path) -> Result<PathBuf, String> {
    let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
    add_keep(&dirs, path).map_err(|error| error.to_string())?;
    Ok(locate_config_file(&dirs))
}
