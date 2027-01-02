use std::collections::HashMap;

use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Filters, Item, Plan, Selection, Size};

use super::EngineSummary;
use crate::out::way_out::WayOut;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedChoice {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResult {
    pub outcome: Outcome,
    pub freed: Size,
}

#[derive(Debug, Clone, Default)]
pub struct Findings {
    pub way_out: WayOut,
    pub warnings: Vec<String>,
    pub engines: Vec<EngineSummary>,
    pub filters: Filters,
    pub takes_everything: bool,
    pub is_about_named_ones: bool,
    pub why_nothing_may_go: Option<&'static str>,
    pub plan: Plan,
    pub selection: Selection,
    pub refused_choices: Vec<RefusedChoice>,
    pub needless_choices: Vec<String>,
    pub results: HashMap<String, ItemResult>,
    pub report: Option<Report>,
}

impl Findings {
    pub fn count_ticked(&self) -> usize {
        self.iterate_ticked().count()
    }

    pub fn find_only_engine(&self) -> Option<&EngineSummary> {
        let mut usable = self
            .engines
            .iter()
            .filter(|engine| engine.problem.is_none());
        let first = usable.next()?;
        usable.next().is_none().then_some(first)
    }

    pub fn iterate_ticked(&self) -> impl Iterator<Item = &Item> {
        let items = self.plan.items.iter();
        items.filter(|item| self.selection.holds(item))
    }
}
