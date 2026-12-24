use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use deepwash_core::exec::{ApplyContext, ApplyEvent, apply};
use deepwash_core::journal::{Journal, Outcome};
use deepwash_core::model::CancelToken;

use super::{Findings, ItemResult, Job};
use crate::console::Console;
use crate::exit::Failure;
use crate::out::text::describe_result;
use crate::session::Session;

const PRINTER_THREAD: &str = "deepwash-results";

pub fn remove(
    job: &Job,
    session: &Session,
    findings: &mut Findings,
    journal: &mut Journal,
    goes_on_without_journal: bool,
    console: &mut Console,
) -> Result<(), Failure> {
    let cancel = job.cancel;
    let (sender, events) = mpsc::channel();
    let output = &mut *console;
    let context = ApplyContext {
        dirs: &session.dirs,
        loaded: &session.loaded,
        guards: vec![(job.provider.tool(), job.guard.clone())],
        journal,
        goes_on_without_journal,
        cancel,
        engine: None,
        events: sender,
    };
    let outcome = thread::scope(|scope| {
        let printer = thread::Builder::new()
            .name(PRINTER_THREAD.into())
            .spawn_scoped(scope, move || collect_results(&events, cancel, output))
            .map_err(|error| {
                Failure::refused(format!("a thread could not be started: {error}. Try again"))
            })?;
        let report = apply(&findings.plan, &findings.selection, context);
        let results = printer.join().unwrap_or_default();
        report
            .map(|report| (report, results))
            .map_err(Failure::refused)
    });
    let (report, results) = outcome?;
    if let Some(reason) = &report.journal_turned_off {
        let warning = format!("the history of this run is incomplete: {reason}");
        console.warn(&warning);
        findings.warnings.push(warning);
    }
    findings.report = Some(report);
    findings.results = results;
    Ok(())
}

fn collect_results(
    events: &Receiver<ApplyEvent>,
    cancel: &CancelToken,
    console: &mut Console,
) -> HashMap<String, ItemResult> {
    let mut started = HashSet::new();
    let mut results = HashMap::new();
    for event in events {
        let (id, outcome, bytes) = match event {
            ApplyEvent::Finished { id, outcome, bytes } => (id, outcome, bytes),
            ApplyEvent::Started(id) => {
                started.insert(id);
                continue;
            }
        };
        let was_only_cancelled = cancel.is_cancelled()
            && !started.contains(&id)
            && matches!(outcome, Outcome::Skipped(_));
        let result = ItemResult { outcome, bytes };
        if !console.writes_json && !was_only_cancelled {
            let _ = console.show(&describe_result(&id, &result, console.painter));
        }
        results.insert(id, result);
    }
    results
}
