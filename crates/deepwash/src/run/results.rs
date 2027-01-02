use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError};

use deepwash_core::exec::ApplyEvent;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{CancelToken, Item, Plan, Tool};

use super::ItemResult;
use super::hold_applications;
use super::waiting::{
    PATIENCE, PROTECTED_FOLDERS_AWAITED, say_what_an_uninstallation_does, say_what_is_awaited,
    say_what_still_runs,
};
use crate::console::Console;
use crate::out::text::describe_result;
use crate::out::way_out::WayOut;

pub type Results = HashMap<String, ItemResult>;

pub struct ResultPrinter<'run, 'console> {
    console: &'run mut Console<'console>,
    cancel: &'run CancelToken,
    labels: HashMap<&'run str, &'run str>,
    way_out: WayOut,
    is_gate_open: bool,
    waits_for_an_engine: bool,
    uninstalls: bool,
    commands: HashSet<&'run str>,
    at_work: Vec<String>,
    started: HashSet<String>,
    results: Results,
}

impl<'run, 'console> ResultPrinter<'run, 'console> {
    pub fn new(
        plan: &'run Plan,
        cancel: &'run CancelToken,
        console: &'run mut Console<'console>,
    ) -> Self {
        let is_command = |item: &&Item| item.target.find_command_line().is_some();
        let commands = plan.items.iter().filter(is_command);
        let objects = plan.items.iter();
        let objects = objects
            .filter(|item| matches!(item.tool, Tool::Docker | Tool::Uninstall) || is_command(item));
        let way_out = plan.items.first().map(|item| WayOut::of(item.tool));
        Self {
            way_out: way_out.unwrap_or_default(),
            console,
            cancel,
            labels: objects
                .map(|item| (item.id.as_str(), item.label.as_str()))
                .collect(),
            is_gate_open: false,
            uninstalls: hold_applications(&plan.items),
            waits_for_an_engine: plan.items.iter().any(|item| item.tool == Tool::Docker),
            commands: commands.map(|item| item.id.as_str()).collect(),
            at_work: Vec::new(),
            started: HashSet::new(),
            results: Results::new(),
        }
    }

    pub fn collect(mut self, events: &Receiver<ApplyEvent>) -> Results {
        let mut has_told = false;
        loop {
            match events.recv_timeout(PATIENCE) {
                Ok(event) => {
                    self.note(event);
                    has_told = false;
                }
                Err(RecvTimeoutError::Timeout) if has_told => {}
                Err(RecvTimeoutError::Timeout) => {
                    self.tell_what_is_awaited();
                    has_told = true;
                }
                Err(RecvTimeoutError::Disconnected) => return self.results,
            }
        }
    }

    fn note(&mut self, event: ApplyEvent) {
        self.is_gate_open = true;
        match event {
            ApplyEvent::GateOpened => {}
            ApplyEvent::Started(id) => {
                self.at_work.push(id.clone());
                self.started.insert(id);
            }
            ApplyEvent::Finished { id, outcome, freed } => {
                self.at_work.retain(|started| *started != id);
                self.finish(id, ItemResult { outcome, freed });
            }
        }
    }

    fn finish(&mut self, id: String, result: ItemResult) {
        let was_only_cancelled = self.cancel.is_cancelled()
            && !self.started.contains(&id)
            && matches!(result.outcome, Outcome::Skipped(_));
        if !self.console.writes_json && !was_only_cancelled {
            let label = self.labels.get(id.as_str()).copied();
            let text = describe_result(&id, label, &result, (self.way_out, self.console.painter));
            let _ = self.console.show(&text);
        }
        self.results.insert(id, result);
    }

    fn tell_what_is_awaited(&mut self) {
        if !self.is_gate_open {
            self.console.tell(&format!("{PROTECTED_FOLDERS_AWAITED}\n"));
            return;
        }
        let at_work = self.at_work.first().map(String::as_str);
        let label = at_work.map(|id| self.labels.get(id).copied().unwrap_or(id));
        let message = match (at_work, label) {
            (Some(_), Some(label)) if self.uninstalls => say_what_an_uninstallation_does(label),
            (Some(id), Some(label)) if self.commands.contains(id) => say_what_still_runs(label),
            _ if !self.waits_for_an_engine => return,
            _ => say_what_is_awaited(label),
        };
        self.console.tell(&format!("{message}\n"));
    }
}
