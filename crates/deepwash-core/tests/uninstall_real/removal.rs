use std::collections::HashMap;
use std::sync::{Arc, mpsc};

use deepwash_core::config::load;
use deepwash_core::exec::{ApplyContext, ApplyEvent, OwnerTools, apply};
use deepwash_core::journal::{Journal, Outcome};
use deepwash_core::model::{CancelToken, Item, Plan, PlanRecorder, Provider, Selection, Tool};
use deepwash_core::platform::{Dirs, Mounts};
use deepwash_core::providers::uninstall::{Uninstall, UninstallGuard};
use deepwash_core::run_lock::lock;
use deepwash_core::safety::mark_refused_items;
use deepwash_core::scan::Walker;

pub struct Computer {
    dirs: Dirs,
    walker: Arc<Walker>,
    tools: OwnerTools,
    cancel: CancelToken,
}

impl Computer {
    pub fn open() -> Self {
        let mounts = Arc::new(Mounts::load().unwrap());
        Self {
            dirs: Dirs::from_env().unwrap(),
            walker: Arc::new(Walker::new(None, mounts).unwrap()),
            tools: OwnerTools::of_this_computer(),
            cancel: CancelToken::new(),
        }
    }

    pub fn scan(&self) -> Plan {
        let provider = Uninstall {
            dirs: self.dirs.clone(),
            walker: Arc::clone(&self.walker),
            tools: self.tools.clone(),
        };
        let (sender, events) = mpsc::channel();
        provider.scan(&self.cancel, &sender).unwrap();
        drop(sender);
        let (mut plan, mut recorder) = (Plan::default(), PlanRecorder::default());
        events
            .iter()
            .for_each(|event| recorder.record(&mut plan, event));
        mark_refused_items(&mut plan, &self.dirs, &load(&self.dirs)).unwrap();
        plan
    }

    pub fn remove(&self, plan: &Plan, ids: &[String]) -> Vec<Outcome> {
        let mut selection = Selection::default();
        selection.apply_flags(plan, ids, &[]).unwrap();
        let guard = UninstallGuard {
            dirs: self.dirs.clone(),
            walker: Arc::clone(&self.walker),
            tools: self.tools.clone(),
            cancel: self.cancel.clone(),
        };
        let run_lock = lock(&self.dirs).unwrap();
        let mut journal = Journal::open(&self.dirs, &run_lock).unwrap();
        let (sender, events) = mpsc::channel();
        let context = ApplyContext {
            dirs: &self.dirs,
            loaded: &load(&self.dirs),
            guards: vec![(Tool::Uninstall, Arc::new(guard))],
            journal: &mut journal,
            goes_on_without_journal: false,
            cancel: &self.cancel,
            engine: None,
            owner_tools: &self.tools,
            events: sender,
        };
        apply(plan, &selection, context).unwrap();
        let finished = events.iter().filter_map(|event| match event {
            ApplyEvent::Finished { id, outcome, .. } => Some((id, outcome)),
            _ => None,
        });
        let outcomes: HashMap<String, Outcome> = finished.collect();
        ids.iter().map(|id| outcomes[id].clone()).collect()
    }
}

pub fn describe(item: &Item) -> String {
    let words = item
        .target
        .find_command_line()
        .unwrap_or_default()
        .join(" ");
    let details = item.details.iter();
    let details: String = details
        .map(|(name, value)| format!("  {name}: {value}\n"))
        .collect();
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    format!(
        "{} {:?} {:?}\n  $ {words}\n{details}  {reasons:?}",
        item.id, item.risk, item.state
    )
}
