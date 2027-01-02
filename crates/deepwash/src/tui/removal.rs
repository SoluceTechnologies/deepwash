mod going;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Size, Ticks, Tool};
use deepwash_core::providers::analyze::Marked;
use deepwash_core::sanitize::clean_text;

pub use going::Going;
use going::list_what_goes;

use super::message::Approved;
use super::view::wrap;
use crate::exit::Failure;
use crate::out::text::{Painter, count_what_goes_and_stays, describe_stakes, name_outcome};
use crate::out::way_out::WayOut;
use crate::run::{
    Fates, Findings, ItemResult, WHEN_THE_TRASH_FREES, describe_last_question,
    say_what_may_be_unique,
};

pub const INDENT: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewRow {
    Title(String),
    Group(String),
    Item(usize),
    Fact(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultRow {
    Item(usize),
    Reason(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoneItem {
    pub id: String,
    pub position: Option<usize>,
    pub result: ItemResult,
}

#[derive(Debug)]
pub struct Removal {
    pub approved: Approved,
    pub totals: Vec<String>,
    pub warnings: Vec<String>,
    pub question: Vec<String>,
    pub way_out: WayOut,
    pub going: Vec<Going>,
    pub review_rows: Vec<ReviewRow>,
    pub width_of_the_review: usize,
    pub first_row: usize,
    pub count: usize,
    pub total: Size,
    pub left_by_the_scan: usize,
    pub started_at: Duration,
    pub last_event_at: Duration,
    pub is_gate_open: bool,
    pub is_stopping: bool,
    pub at_work: Vec<String>,
    pub done: Vec<DoneItem>,
    pub freed: Size,
    pub outcome: Option<Result<Report, Failure>>,
    pub result_rows: Vec<ResultRow>,
    width_of_the_rows: usize,
    holds_data: bool,
    ticks: Ticks,
    painter: Painter,
}

impl Removal {
    pub fn review(
        tool: Tool,
        findings: Arc<Findings>,
        marked: Arc<[Marked]>,
        painter: Painter,
    ) -> Self {
        let ticks = Ticks::read(&findings.plan, &findings.selection);
        let stakes = describe_stakes(&findings, painter);
        let mut totals = count_what_goes_and_stays(&findings, painter);
        let fates = Fates::read(&findings);
        let way_out = fates.choose_way_out();
        if !fates.to_the_trash.is_empty() {
            totals = format!("{}\n{WHEN_THE_TRASH_FREES}", totals.trim_end());
        }
        let unique = say_what_may_be_unique(&findings);
        let warnings = unique.into_iter().chain(stakes.lines().map(Into::into));
        let left = findings.iterate_ticked().filter(|item| {
            let chosen_by_the_scan = match item.tool {
                Tool::Analyze | Tool::Uninstall => true,
                Tool::Clean | Tool::Docker | Tool::Purge | Tool::Installer | Tool::Optimize => {
                    item.preselected
                }
            };
            !chosen_by_the_scan
        });
        let left_by_the_scan = left.count();
        let holds_data = findings.selection.has_data(&findings.plan);
        Self {
            totals: totals.lines().map(Into::into).collect(),
            warnings: warnings.collect(),
            question: Vec::new(),
            way_out,
            going: list_what_goes(&findings, &ticks),
            review_rows: Vec::new(),
            width_of_the_review: 0,
            first_row: 0,
            count: ticks.count(),
            total: ticks.total(&findings.plan),
            left_by_the_scan,
            started_at: Duration::ZERO,
            last_event_at: Duration::ZERO,
            is_gate_open: false,
            is_stopping: false,
            at_work: Vec::new(),
            done: Vec::new(),
            freed: Size::Exact(0),
            outcome: None,
            result_rows: Vec::new(),
            width_of_the_rows: 0,
            holds_data,
            ticks,
            painter,
            approved: Approved {
                tool,
                findings,
                marked,
                goes_on_without_journal: false,
            },
        }
    }

    pub fn is_enter_enough(&self) -> bool {
        !self.holds_data
    }

    pub fn start(&mut self, now: Duration) {
        self.first_row = 0;
        self.started_at = now;
        self.last_event_at = now;
        self.is_gate_open = false;
        self.is_stopping = false;
    }

    pub fn prepare_question(&mut self) {
        self.question = describe_last_question(&self.approved.findings, None, self.painter);
        self.approved.goes_on_without_journal = false;
        self.first_row = 0;
    }

    pub fn iterate_outcomes(&self) -> impl Iterator<Item = (&str, &Outcome)> {
        let done = self.done.iter();
        done.map(|done| (done.id.as_str(), &done.result.outcome))
    }

    pub fn iterate_removed_ids(&self) -> impl Iterator<Item = &str> {
        let removed = self
            .iterate_outcomes()
            .filter(|(_, outcome)| matches!(outcome, Outcome::Removed | Outcome::Trashed));
        removed.map(|(id, _)| id)
    }

    pub fn iterate_paths(
        &self,
        is_wanted: impl Fn(&Outcome) -> bool,
    ) -> impl Iterator<Item = PathBuf> {
        let wanted = self
            .iterate_outcomes()
            .filter(move |(_, outcome)| is_wanted(outcome));
        let items = wanted.filter_map(|(id, _)| self.find_item(id));
        items.filter_map(|item| item.find_path().map(Path::to_path_buf))
    }

    pub fn fills_the_trash(&self) -> bool {
        matches!(self.way_out, WayOut::ToTheTrash | WayOut::InTwoWays)
            && self.approved.tool != Tool::Clean
    }

    pub fn ask_again_without_journal(&mut self, problem: String) {
        self.question =
            describe_last_question(&self.approved.findings, Some(&problem), self.painter);
        self.approved.goes_on_without_journal = true;
        self.first_row = 0;
    }

    pub fn follow(&mut self, event: ApplyEvent, now: Duration) {
        self.last_event_at = now;
        self.is_gate_open = true;
        match event {
            ApplyEvent::GateOpened => {}
            ApplyEvent::Started(id) => self.at_work.push(id),
            ApplyEvent::Finished { id, outcome, freed } => {
                self.at_work.retain(|started| *started != id);
                self.freed = self.freed + freed;
                self.done.push(DoneItem {
                    position: self.ticks.find(&id),
                    id,
                    result: ItemResult { outcome, freed },
                });
            }
        }
    }

    pub fn finish(&mut self, outcome: Result<Report, Failure>) {
        self.first_row = 0;
        self.at_work.clear();
        self.done.sort_by_key(|done| match done.result.outcome {
            Outcome::Failed(_) => 0,
            Outcome::Skipped(_) => 1,
            Outcome::Removed | Outcome::Trashed => 2,
        });
        self.outcome = Some(outcome);
    }

    pub fn lay_out_result(&mut self, width: usize) {
        if self.outcome.is_none() || self.width_of_the_rows == width {
            return;
        }
        self.width_of_the_rows = width;
        self.result_rows.clear();
        for (index, done) in self.done.iter().enumerate() {
            self.result_rows.push(ResultRow::Item(index));
            let (_, reason) = name_outcome(&done.result.outcome, self.approved.findings.way_out);
            let reason = reason.map(|reason| clean_text(reason.as_ref()));
            let lines = reason.map(|reason| wrap(&reason, width.saturating_sub(INDENT + 1)));
            let lines = lines.into_iter().flatten();
            self.result_rows.extend(lines.map(ResultRow::Reason));
        }
    }

    pub fn find_label<'removal>(&'removal self, id: &'removal str) -> &'removal str {
        self.find_item(id).map_or(id, |item| &item.label)
    }

    pub fn is_command(&self, id: &str) -> bool {
        let item = self.find_item(id);
        item.is_some_and(|item| item.target.find_command_line().is_some())
    }

    fn find_item(&self, id: &str) -> Option<&Item> {
        let position = self.ticks.find(id)?;
        self.approved.findings.plan.items.get(position)
    }
}
