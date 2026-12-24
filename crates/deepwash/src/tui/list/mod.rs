mod carry;
mod choices;
mod rows;
mod view;

use std::sync::Arc;
use std::time::Duration;

use deepwash_core::model::{Item, PlanRecorder, ScanEvent, Size, Ticks, Tool};

pub use choices::TickedMany;
pub use rows::{Row, Sort, put_titles_between};
pub use view::View;

use super::message::Scanned;
use crate::exit::Failure;
use crate::run::Findings;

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
}

#[derive(Debug)]
struct Earlier {
    findings: Arc<Findings>,
    touches: Vec<Touch>,
}

#[derive(Debug)]
pub struct ToolList {
    pub tool: Tool,
    pub phase: Phase,
    pub findings: Arc<Findings>,
    pub ticks: Ticks,
    pub total: Size,
    pub view: View,
    touches: Vec<Touch>,
    earlier: Option<Earlier>,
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
            view: View::default(),
            touches: Vec::new(),
            earlier: None,
            recorder: PlanRecorder::default(),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self.phase, Phase::Scanning { .. })
    }

    pub fn start_scan(&mut self, now: Duration) {
        if self.is_ready() {
            self.earlier = Some(Earlier {
                findings: Arc::clone(&self.findings),
                touches: std::mem::take(&mut self.touches),
            });
        }
        self.view.remember_item(&self.findings.plan);
        self.recorder = PlanRecorder::default();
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

    pub fn record(&mut self, event: ScanEvent) {
        if !self.is_scanning() {
            return;
        }
        let is_item = matches!(event, ScanEvent::Item(_));
        let plan = &mut Arc::make_mut(&mut self.findings).plan;
        self.recorder.record(plan, event);
        if is_item {
            self.view.append_last(plan);
        }
    }

    pub fn finish_scan(&mut self, result: Result<Scanned, Failure>) -> Vec<String> {
        if !self.is_scanning() {
            return Vec::new();
        }
        let mut scanned = match result {
            Ok(scanned) => scanned,
            Err(failure) => {
                self.phase = Phase::Failed(failure);
                self.findings = Arc::default();
                self.view.clear_rows();
                return Vec::new();
            }
        };
        let (touches, changed) = match self.earlier.take() {
            Some(earlier) => earlier.carry_over(&mut scanned),
            None => (carry::note_named_items(&scanned), Vec::new()),
        };
        self.touches = touches;
        self.findings = Arc::new(scanned.findings);
        self.ticks = scanned.ticks;
        self.total = self.ticks.total(&self.findings.plan);
        self.phase = Phase::Ready;
        self.view.show(&self.findings.plan);
        changed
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
