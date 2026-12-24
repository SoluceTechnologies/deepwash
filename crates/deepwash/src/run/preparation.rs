use std::sync::mpsc;

use deepwash_core::model::{CancelToken, Plan, Provider, ProviderError};
use deepwash_core::providers::docker::Engine;
use deepwash_core::safety::mark_refused_items;

use super::choice::choose;
use super::engines::EngineScan;
use super::order::put_biggest_projects_first;
use super::{Findings, Job, Work};
use crate::cli::Global;
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::session::Session;

pub fn scan(
    job: &Job,
    may_remove: bool,
    console: &mut Console,
    findings: &mut Findings,
) -> Result<Vec<Engine>, Failure> {
    match &job.work {
        Work::Folders { provider, .. } => {
            findings.plan = scan_folders(*provider, job.cancel)?;
            Ok(Vec::new())
        }
        Work::Engines(search) => EngineScan {
            search,
            may_remove,
            cancel: job.cancel,
            console,
            findings,
        }
        .run(),
    }
}

fn scan_folders(provider: &dyn Provider, cancel: &CancelToken) -> Result<Plan, Failure> {
    let (sender, events) = mpsc::channel();
    let outcome = provider.scan(cancel, &sender);
    drop(sender);
    outcome.map_err(explain)?;
    let mut plan = Plan::default();
    for event in events {
        plan.record(event);
    }
    put_biggest_projects_first(&mut plan.items);
    Ok(plan)
}

pub fn prepare(
    findings: &mut Findings,
    job: &Job,
    session: &Session,
    global: &Global,
) -> Result<(), Failure> {
    if let Err(error) = mark_refused_items(&mut findings.plan, &session.dirs, &session.loaded) {
        if global.may_remove() {
            return Err(Failure::refused(error));
        }
        findings
            .warnings
            .push(format!("--apply would be refused: {error}"));
    }
    let takes_everything = match &job.work {
        Work::Folders { .. } => false,
        Work::Engines(search) => search.options.all,
    };
    choose(findings, job.choice, job.filters, takes_everything)
}

fn explain(error: ProviderError) -> Failure {
    let exit = match error {
        ProviderError::Unavailable { .. } => Exit::Unavailable,
        ProviderError::Refused(_) => Exit::Refused,
        ProviderError::Cancelled => Exit::Cancelled,
        _ => Exit::SomeFailed,
    };
    Failure::new(exit, error)
}
