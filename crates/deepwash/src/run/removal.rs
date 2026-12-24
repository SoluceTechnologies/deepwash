use std::sync::{Arc, mpsc};
use std::thread;

use deepwash_core::exec::{ApplyContext, EngineOps, Report, apply};
use deepwash_core::journal::Journal;
use deepwash_core::model::{CancelToken, Plan, Selection, Tool};
use deepwash_core::providers::docker::Engine;
use deepwash_core::safety::Guard;

use super::engine_removal::remove_from_engines;
use super::results::{ResultPrinter, Results};
use super::{Findings, Job, Work};
use crate::console::Console;
use crate::exit::Failure;
use crate::session::Session;

const PRINTER_THREAD: &str = "deepwash-results";

pub struct Removal<'run, 'lock, 'console> {
    pub session: &'run Session,
    pub cancel: &'run CancelToken,
    pub journal: &'run mut Journal<'lock>,
    pub goes_on_without_journal: bool,
    pub console: &'run mut Console<'console>,
}

#[derive(Default)]
pub struct Done {
    pub report: Report,
    pub results: Results,
}

pub fn remove(
    job: &Job,
    findings: &mut Findings,
    engines: &[Engine],
    mut removal: Removal,
) -> Result<(), Failure> {
    let done = match &job.work {
        Work::Folders { provider, guard } => {
            let guards = vec![(provider.tool(), Arc::clone(guard))];
            removal.apply(&findings.plan, &findings.selection, guards, None)?
        }
        Work::Engines(_) => remove_from_engines(&mut removal, findings, engines)?,
    };
    if let Some(reason) = &done.report.journal_turned_off {
        let warning = format!("the history of this run is incomplete: {reason}");
        removal.console.warn(&warning);
        findings.warnings.push(warning);
    }
    findings.report = Some(done.report);
    findings.results = done.results;
    Ok(())
}

impl Removal<'_, '_, '_> {
    pub fn apply(
        &mut self,
        plan: &Plan,
        selection: &Selection,
        guards: Vec<(Tool, Arc<dyn Guard>)>,
        engine: Option<&dyn EngineOps>,
    ) -> Result<Done, Failure> {
        let (sender, events) = mpsc::channel();
        let printer = ResultPrinter::new(plan, self.cancel, self.console);
        let context = ApplyContext {
            dirs: &self.session.dirs,
            loaded: &self.session.loaded,
            guards,
            journal: self.journal,
            goes_on_without_journal: self.goes_on_without_journal,
            cancel: self.cancel,
            engine,
            events: sender,
        };
        thread::scope(|scope| {
            let printer = thread::Builder::new()
                .name(PRINTER_THREAD.into())
                .spawn_scoped(scope, move || printer.collect(&events))
                .map_err(|error| {
                    Failure::refused(format!("a thread could not be started: {error}. Try again"))
                })?;
            let report = apply(plan, selection, context);
            let results = printer.join().unwrap_or_default();
            report
                .map(|report| Done { report, results })
                .map_err(Failure::refused)
        })
    }
}
