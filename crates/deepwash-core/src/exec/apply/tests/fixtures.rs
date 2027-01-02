use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

use super::fake_engine::FakeEngine;
use crate::config::{Config, Loaded};
use crate::exec::apply::run::apply_through;
use crate::exec::{ApplyContext, ApplyEvent, EngineOps, OwnerTools, Report, Trash};
use crate::journal::{Journal, Outcome};
use crate::model::{CancelToken, Item, Plan, Selection, Size, Tool};
use crate::run_lock::lock;
use crate::safety::tests::fixtures::{GateOptions, TemporaryHome};
use crate::safety::{Gate, Guard};

pub struct Workshop {
    pub home: TemporaryHome,
    pub plan: Plan,
    pub cancel: CancelToken,
    pub loaded: Loaded,
    pub reads_real_mounts: bool,
    pub mounted: Vec<PathBuf>,
    pub goes_on_without_journal: bool,
    pub sandbox: Option<PathBuf>,
    pub keep: Vec<PathBuf>,
    pub owner_tools: OwnerTools,
    pub trash: Trash,
    guard: Option<(Tool, Arc<dyn Guard>)>,
}

pub struct Applied {
    pub report: Report,
    pub events: Vec<ApplyEvent>,
    pub outcomes: HashMap<String, (Outcome, Size)>,
}

impl Workshop {
    pub fn new() -> Self {
        let home = TemporaryHome::new();
        Self {
            owner_tools: OwnerTools::in_folder(&home.outer_folder().join("system")),
            keep: Vec::new(),
            trash: Trash::made_up_in(&home.dirs.home),
            home,
            plan: Plan::default(),
            cancel: CancelToken::new(),
            loaded: Loaded {
                config: Config::default(),
                ..Loaded::default()
            },
            reads_real_mounts: false,
            mounted: Vec::new(),
            goes_on_without_journal: false,
            sandbox: None,
            guard: None,
        }
    }

    pub fn with_projects(names: &[&str]) -> Self {
        let mut workshop = Self::new();
        for name in names {
            workshop.add_project(name);
        }
        workshop
    }

    pub fn add_project(&mut self, name: &str) -> PathBuf {
        self.home
            .create_file(&format!("projects/{name}/src/main.rs"));
        self.home
            .create_large_file(&format!("projects/{name}/target/debug/app"));
        let target = self.target(name);
        self.add_folder(name, &target);
        target
    }

    pub fn add_folder(&mut self, id: &str, folder: &Path) {
        self.add_item(Item {
            id: id.into(),
            label: format!("label of {id}"),
            ..self.home.describe(folder)
        });
    }

    pub fn add_item(&mut self, item: Item) {
        self.plan.items.push(item);
    }

    pub fn target(&self, name: &str) -> PathBuf {
        self.home.path(&format!("projects/{name}/target"))
    }

    pub fn guard_with(&mut self, guard: impl Guard + 'static) {
        self.guard_tool_with(Tool::Purge, guard);
    }

    pub fn guard_tool_with(&mut self, tool: Tool, guard: impl Guard + 'static) {
        self.guard = Some((tool, Arc::new(guard)));
    }

    pub fn journal_file(&self) -> PathBuf {
        self.home.dirs.state.join("journal.jsonl")
    }

    pub fn read_journal(&self) -> String {
        fs::read_to_string(self.journal_file()).unwrap()
    }

    fn open_gate(&self) -> Gate {
        let gate = self.home.build_gate(GateOptions {
            reads_real_mounts: self.reads_real_mounts,
            mounted: self.mounted.clone(),
            sandbox: self.sandbox.as_deref().map(Path::as_os_str),
            keep: self.keep.clone(),
            ..GateOptions::default()
        });
        match &self.guard {
            Some((tool, guard)) => gate.with_guard(*tool, Arc::clone(guard)),
            None => gate,
        }
    }

    pub fn apply_everything(&self) -> Applied {
        self.apply(None, |_| {})
    }

    pub fn apply_with_engine(&self, engine: &FakeEngine) -> Applied {
        engine.hold_objects_of(&self.plan);
        self.apply(Some(engine), |_| {})
    }

    pub fn apply(
        &self,
        engine: Option<&dyn EngineOps>,
        change_after_opening_the_journal: impl FnOnce(&Self),
    ) -> Applied {
        let mut selection = Selection::default();
        selection.select_all(&self.plan);
        self.apply_selection(&selection, engine, change_after_opening_the_journal)
    }

    pub fn apply_selection(
        &self,
        selection: &Selection,
        engine: Option<&dyn EngineOps>,
        change_after_opening_the_journal: impl FnOnce(&Self),
    ) -> Applied {
        let run_lock = lock(&self.home.dirs).unwrap();
        let mut journal = Journal::open(&self.home.dirs, &run_lock).unwrap();
        change_after_opening_the_journal(self);
        let (sender, receiver) = mpsc::channel();
        let context = ApplyContext {
            dirs: &self.home.dirs,
            loaded: &self.loaded,
            guards: Vec::new(),
            journal: &mut journal,
            goes_on_without_journal: self.goes_on_without_journal,
            cancel: &self.cancel,
            engine,
            owner_tools: &self.owner_tools,
            events: sender,
        };
        let report = apply_through(
            &self.open_gate(),
            &self.trash,
            &self.plan,
            selection,
            context,
        )
        .unwrap();
        let events: Vec<ApplyEvent> = receiver.iter().collect();
        let outcomes = events.iter().filter_map(read_outcome).collect();
        Applied {
            report,
            events,
            outcomes,
        }
    }
}

fn read_outcome(event: &ApplyEvent) -> Option<(String, (Outcome, Size))> {
    match event {
        ApplyEvent::GateOpened | ApplyEvent::Started(_) => None,
        ApplyEvent::Finished { id, outcome, freed } => {
            Some((id.clone(), (outcome.clone(), *freed)))
        }
    }
}

impl Applied {
    pub fn outcome(&self, id: &str) -> &Outcome {
        &self.outcomes[id].0
    }

    pub fn list_started(&self) -> Vec<&str> {
        let started = self.events.iter().filter_map(|event| match event {
            ApplyEvent::Started(id) => Some(id.as_str()),
            ApplyEvent::GateOpened | ApplyEvent::Finished { .. } => None,
        });
        started.collect()
    }

    pub fn explain_skip(&self, id: &str) -> &str {
        match self.outcome(id) {
            Outcome::Skipped(reason) => reason,
            other => panic!("{id} was not skipped: {other:?}"),
        }
    }

    pub fn explain_failure(&self, id: &str) -> &str {
        match self.outcome(id) {
            Outcome::Failed(reason) => reason,
            other => panic!("{id} did not fail: {other:?}"),
        }
    }
}
