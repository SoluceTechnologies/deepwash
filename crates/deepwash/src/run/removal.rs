use std::sync::{Arc, mpsc};
use std::thread;

use deepwash_core::config::{Loaded, load};
use deepwash_core::exec::{ApplyContext, EngineOps, Report, apply};
use deepwash_core::journal::Journal;
use deepwash_core::model::{CancelToken, Plan, Selection, Tool};
use deepwash_core::providers::ProjectGuard;
use deepwash_core::providers::docker::Engine;
use deepwash_core::safety::Guard;
use deepwash_core::scan::forget_total;

use super::engine_removal::remove_from_engines;
use super::results::Results;
use super::{Findings, Observer, Work};
use crate::exit::Failure;
use crate::session::Session;

const PRINTER_THREAD: &str = "deepwash-results";

pub struct Removal<'run, 'lock> {
    pub session: &'run Session,
    pub cancel: &'run CancelToken,
    pub journal: &'run mut Journal<'lock>,
    pub goes_on_without_journal: bool,
    pub observer: &'run mut dyn Observer,
}

#[derive(Default)]
pub struct Done {
    pub report: Report,
    pub results: Results,
}

pub fn remove(
    work: &Work,
    findings: &Findings,
    engines: &[Engine],
    mut removal: Removal,
) -> Result<Done, Failure> {
    let tool = match work {
        Work::Folders { provider, .. } => provider.tool(),
        Work::Engines(_) => Tool::Docker,
    };
    let dirs = &removal.session.dirs;
    let _ = forget_total(dirs, tool);
    let done = match work {
        Work::Folders { guard, .. } => {
            let loaded = load(dirs);
            let guard = ProjectGuard {
                recent_days: loaded.config.recent_days,
                ..(*guard).clone()
            };
            let guards: Vec<(Tool, Arc<dyn Guard>)> = vec![(tool, Arc::new(guard))];
            removal.apply(&loaded, &findings.plan, &findings.selection, guards, None)
        }
        Work::Engines(_) => remove_from_engines(&mut removal, findings, engines),
    };
    let _ = forget_total(dirs, tool);
    done
}

impl Removal<'_, '_> {
    pub fn apply(
        &mut self,
        loaded: &Loaded,
        plan: &Plan,
        selection: &Selection,
        guards: Vec<(Tool, Arc<dyn Guard>)>,
        engine: Option<&dyn EngineOps>,
    ) -> Result<Done, Failure> {
        let (sender, events) = mpsc::channel();
        let (observer, cancel) = (&mut *self.observer, self.cancel);
        let context = ApplyContext {
            dirs: &self.session.dirs,
            loaded,
            guards,
            journal: self.journal,
            goes_on_without_journal: self.goes_on_without_journal,
            cancel,
            engine,
            events: sender,
        };
        thread::scope(|scope| {
            let printer = thread::Builder::new()
                .name(PRINTER_THREAD.into())
                .spawn_scoped(scope, move || {
                    observer.follow_removal(plan, cancel, &events)
                })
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
