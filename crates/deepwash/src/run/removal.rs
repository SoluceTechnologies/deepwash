use std::sync::{Arc, mpsc};
use std::thread;

use deepwash_core::config::{Loaded, load};
use deepwash_core::exec::{ApplyContext, EngineOps, OwnerTools, Report, apply};
use deepwash_core::journal::Journal;
use deepwash_core::model::{CancelToken, Plan, Selection, Tool};
use deepwash_core::providers::docker::Engine;
use deepwash_core::safety::Guard;
use deepwash_core::scan::forget_total;

use super::applications::list_what_is_still_there;
use super::engine_removal::remove_from_engines;
use super::results::Results;
use super::{Findings, MakeGuard, Observer, Work};
use crate::exit::Failure;
use crate::session::Session;

const PRINTER_THREAD: &str = "deepwash-results";

pub struct Removal<'run, 'lock> {
    pub session: &'run Session,
    pub cancel: &'run CancelToken,
    pub journal: &'run mut Journal<'lock>,
    pub goes_on_without_journal: bool,
    pub observer: &'run mut dyn Observer,
    pub owner_tools: &'run OwnerTools,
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
    match work {
        Work::Folders { provider, guards } => {
            let cancel = removal.cancel;
            let tool = provider.tool();
            let mut done = remove_folders(tool, *guards, findings, &mut removal)?;
            let heard = (&mut *removal.observer, cancel);
            list_what_is_still_there(*provider, findings, &mut done, heard);
            Ok(done)
        }
        Work::Engines(_) => {
            let dirs = &removal.session.dirs;
            let _ = forget_total(dirs, Tool::Docker);
            let done = remove_from_engines(&mut removal, findings, engines);
            let _ = forget_total(dirs, Tool::Docker);
            done
        }
    }
}

pub fn remove_folders(
    tool: Tool,
    guards: &dyn MakeGuard,
    findings: &Findings,
    removal: &mut Removal,
) -> Result<Done, Failure> {
    let dirs = &removal.session.dirs;
    let forget_wrong_totals = || {
        for tool in list_tools_with_a_wrong_total(tool) {
            let _ = forget_total(dirs, *tool);
        }
    };
    forget_wrong_totals();
    let loaded = load(dirs);
    let guards = vec![(tool, guards.make_guard(&loaded.config))];
    let done = removal.apply(&loaded, &findings.plan, &findings.selection, guards, None);
    forget_wrong_totals();
    done
}

pub fn list_tools_with_a_wrong_total(removing: Tool) -> &'static [Tool] {
    match removing {
        Tool::Analyze | Tool::Installer | Tool::Uninstall => &Tool::ALL,
        Tool::Clean => &[Tool::Clean],
        Tool::Docker => &[Tool::Docker],
        Tool::Purge => &[Tool::Purge],
        Tool::Optimize => &[],
    }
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
            owner_tools: self.owner_tools,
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
