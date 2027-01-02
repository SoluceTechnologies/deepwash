mod carry;
mod choices;
mod rows;
mod view;

use std::sync::Arc;
use std::time::Duration;

use deepwash_core::model::{Item, PlanRecorder, ScanEvent, Size, Ticks, Tool};

pub use carry::ChangedTicks;
use carry::{ChoicesOfAbsentItems, Earlier};
pub use choices::TickedMany;
pub use rows::{Grouping, Row, Sort, name_group, put_titles_between};
pub use view::View;

use super::app::Places;
use super::message::Scanned;
use crate::exit::Failure;
use crate::run::{Findings, Reclaimable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    NotStarted,
    Scanning {
        since: Duration,
        awaited: Option<String>,
    },
    Ready,
    Failed(Failure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    Never,
    Ticked,
    Unticked,
    Gone,
}

#[derive(Debug)]
pub struct ToolList {
    pub tool: Tool,
    pub phase: Phase,
    pub findings: Arc<Findings>,
    pub ticks: Ticks,
    pub total: Size,
    pub could_be_freed: Reclaimable,
    pub is_outdated: bool,
    pub view: View,
    touches: Vec<Touch>,
    earlier: Option<Earlier>,
    absent: ChoicesOfAbsentItems,
    recorder: PlanRecorder,
}

impl ToolList {
    pub fn new(tool: Tool) -> Self {
        Self {
            tool,
            phase: Phase::NotStarted,
            findings: Arc::default(),
            ticks: Ticks::default(),
            total: Size::Exact(0),
            could_be_freed: Reclaimable::default(),
            is_outdated: false,
            view: View::sorted_by(Sort::choose_first(tool)),
            touches: Vec::new(),
            earlier: None,
            absent: ChoicesOfAbsentItems::default(),
            recorder: PlanRecorder::for_a_page(),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    pub fn find_failure(&self) -> Option<&Failure> {
        match &self.phase {
            Phase::Failed(failure) => Some(failure),
            Phase::NotStarted | Phase::Scanning { .. } | Phase::Ready => None,
        }
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self.phase, Phase::Scanning { .. })
    }

    pub fn start_scan(&mut self, now: Duration) {
        if self.is_ready() {
            self.earlier = Some(Earlier {
                findings: Arc::clone(&self.findings),
                ticks: std::mem::take(&mut self.ticks),
                touches: std::mem::take(&mut self.touches),
            });
        }
        self.is_outdated = false;
        self.view.remember_item(&self.findings.plan);
        self.recorder = PlanRecorder::for_a_page();
        self.findings = Arc::default();
        self.ticks = Ticks::default();
        self.total = Size::Exact(0);
        self.view.clear_rows();
        self.phase = Phase::Scanning {
            since: now,
            awaited: None,
        };
    }

    pub fn wait_for(&mut self, what: String) {
        if let Phase::Scanning { awaited, .. } = &mut self.phase {
            *awaited = Some(what);
        }
    }

    pub fn find_awaited(&self) -> Option<&str> {
        match &self.phase {
            Phase::Scanning { awaited, .. } => awaited.as_deref(),
            Phase::NotStarted | Phase::Ready | Phase::Failed(_) => None,
        }
    }

    pub fn record(&mut self, event: ScanEvent) {
        if !self.is_scanning() {
            return;
        }
        let plan = &mut Arc::make_mut(&mut self.findings).plan;
        let count = plan.items.len();
        self.recorder.record(plan, event);
        if plan.items.len() > count {
            self.view.append_last(plan);
        }
    }

    pub fn finish_scan(&mut self, result: Result<Scanned, Failure>) -> ChangedTicks {
        if !self.is_scanning() {
            return ChangedTicks::default();
        }
        self.view.remember_item(&self.findings.plan);
        let mut scanned = match result {
            Ok(scanned) => scanned,
            Err(failure) => {
                self.phase = Phase::Failed(failure);
                self.findings = Arc::default();
                self.view.clear_rows();
                return ChangedTicks::default();
            }
        };
        let (touches, changed) = match self.earlier.take() {
            Some(earlier) => earlier.carry_over(&mut scanned, &mut self.absent),
            None => (carry::note_named_items(&scanned), ChangedTicks::default()),
        };
        self.touches = touches;
        self.findings = Arc::new(scanned.findings);
        self.ticks = scanned.ticks;
        self.total = self.ticks.total(&self.findings.plan);
        self.could_be_freed = if self.findings.selection.has_exclusions() {
            Reclaimable::read(&self.findings, &self.ticks)
        } else {
            scanned.could_be_freed
        };
        self.phase = Phase::Ready;
        self.view.show(&self.findings.plan);
        changed
    }

    pub fn forget_removed<'removal>(&mut self, ids: impl Iterator<Item = &'removal str>) {
        for position in ids.filter_map(|id| self.ticks.find(id)) {
            if let Some(touch) = self.touches.get_mut(position) {
                *touch = Touch::Gone;
            }
        }
    }

    pub fn forget_what_is_in(&mut self, gone: &Places) {
        let items = self.findings.plan.items.iter();
        for (item, touch) in items.zip(&mut self.touches) {
            if item.find_path().is_some_and(|path| gone.cover(path)) {
                *touch = Touch::Gone;
            }
        }
    }

    pub fn may_hold_one_of(&self, changed: &Places) -> bool {
        if self.is_scanning() {
            return !changed.are_none() && !matches!(self.tool, Tool::Docker | Tool::Optimize);
        }
        let mut paths = self.findings.plan.items.iter().filter_map(Item::find_path);
        paths.any(|path| changed.concern(path))
    }

    pub fn add_warning(&mut self, warning: String) {
        Arc::make_mut(&mut self.findings).warnings.push(warning);
    }

    pub fn find_item_at_cursor(&self) -> Option<(usize, &Item)> {
        let position = self.view.find_position()?;
        Some((position, self.findings.plan.items.get(position)?))
    }

    pub fn count_ticked_out_of_sight(&self) -> usize {
        let shown = self.view.iterate_positions();
        let shown = shown.filter(|position| self.ticks.holds(*position)).count();
        self.ticks.count().saturating_sub(shown)
    }
}
