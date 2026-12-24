use std::sync::mpsc;

use deepwash_core::model::{CancelToken, Plan, Provider, ProviderError};
use deepwash_core::safety::mark_refused_items;

use super::Findings;
use super::choice::choose;
use super::filters::Filters;
use super::order::put_biggest_projects_first;
use crate::cli::{Global, ItemChoice};
use crate::exit::{Exit, Failure};
use crate::session::Session;

pub fn scan(provider: &dyn Provider, cancel: &CancelToken) -> Result<Plan, Failure> {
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
    session: &Session,
    global: &Global,
    choice: &ItemChoice,
) -> Result<(), Failure> {
    if let Err(error) = mark_refused_items(&mut findings.plan, &session.dirs, &session.loaded) {
        if global.may_remove() {
            return Err(Failure::refused(error));
        }
        findings
            .warnings
            .push(format!("--apply would be refused: {error}"));
    }
    choose(findings, choice, &Filters::read(choice))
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
