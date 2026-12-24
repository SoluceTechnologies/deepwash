use std::collections::HashMap;

use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Plan, Selection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedChoice {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResult {
    pub outcome: Outcome,
    pub bytes: u64,
}

#[derive(Debug, Default)]
pub struct Findings {
    pub warnings: Vec<String>,
    pub plan: Plan,
    pub hidden_count: usize,
    pub excluded_ids: Vec<String>,
    pub selection: Selection,
    pub refused_choices: Vec<RefusedChoice>,
    pub results: HashMap<String, ItemResult>,
    pub report: Option<Report>,
}

impl Findings {
    pub fn count_ticked(&self) -> usize {
        let items = self.plan.items.iter();
        items.filter(|item| self.selection.holds(item)).count()
    }
}
