use std::sync::Arc;
use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Size, Ticks};
use deepwash_core::sanitize::clean_text;

use super::list::{Grouping, Row, ToolList, put_titles_between};
use super::message::Approved;
use super::text;
use super::view::wrap;
use crate::exit::Failure;
use crate::out::text::{Painter, count_what_goes_and_stays, describe_stakes, name_outcome};
use crate::run::{
    Fates, Findings, ItemResult, WHEN_THE_TRASH_FREES, describe_question, say_what_may_be_unique,
};

pub const INDENT: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Going {
    Along,
    Group(usize),
    Item(usize),
}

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
    pub what_happens: &'static str,
    pub going: Vec<Going>,
    pub review_rows: Vec<ReviewRow>,
    pub width_of_the_review: usize,
    pub first_row: usize,
    pub count: usize,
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
    pub fn review(list: &ToolList, painter: Painter) -> Self {
        let findings = Arc::clone(&list.findings);
        let stakes = describe_stakes(&findings, painter);
        let mut totals = count_what_goes_and_stays(&findings, painter);
        let fates = Fates::read(&findings);
        let what_happens = match (fates.for_good.is_empty(), fates.to_the_trash.is_empty()) {
            (_, true) => findings.wording.write_title_of_the_review(),
            (true, false) => text::GOES_TO_THE_TRASH,
            (false, false) => text::GOES_IN_TWO_WAYS,
        };
        if !fates.to_the_trash.is_empty() {
            totals = format!("{}\n{WHEN_THE_TRASH_FREES}", totals.trim_end());
        }
        let unique = say_what_may_be_unique(&findings);
        let warnings = unique.into_iter().chain(stakes.lines().map(Into::into));
        let left = findings.iterate_ticked().filter(|item| !item.preselected);
        let left_by_the_scan = left.count();
        let holds_data = findings.selection.has_data(&findings.plan);
        Self {
            totals: totals.lines().map(Into::into).collect(),
            warnings: warnings.collect(),
            question: Vec::new(),
            what_happens,
            going: list_what_goes(&findings, &list.ticks),
            review_rows: Vec::new(),
            width_of_the_review: 0,
            first_row: 0,
            count: list.ticks.count(),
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
            ticks: list.ticks.clone(),
            painter,
            approved: Approved {
                tool: list.tool,
                findings,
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
        self.question = ask(&self.approved.findings, None, self.painter);
        self.approved.goes_on_without_journal = false;
        self.first_row = 0;
    }

    pub fn iterate_removed_ids(&self) -> impl Iterator<Item = &str> {
        let removed = self.done.iter().filter(|done| {
            let outcome = &done.result.outcome;
            matches!(outcome, Outcome::Removed | Outcome::Trashed)
        });
        removed.map(|done| done.id.as_str())
    }

    pub fn ask_again_without_journal(&mut self, problem: String) {
        self.question = ask(&self.approved.findings, Some(&problem), self.painter);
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
            let (_, reason) = name_outcome(&done.result.outcome, self.approved.findings.wording);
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

fn ask(findings: &Findings, journal_problem: Option<&str>, painter: Painter) -> Vec<String> {
    let question = describe_question(findings, journal_problem, painter);
    question.lines().map(Into::into).collect()
}

fn list_what_goes(findings: &Findings, ticks: &Ticks) -> Vec<Going> {
    let plan = &findings.plan;
    let ticked = (0..plan.items.len()).filter(|position| ticks.holds(*position));
    let (along, alone): (Vec<usize>, Vec<usize>) =
        ticked.partition(|position| ticks.goes_with_another(*position));
    let group = |positions: &[usize]| {
        let rows = put_titles_between(plan, positions, Grouping::ByKind).into_iter();
        rows.map(|row| match row {
            Row::Title(position) => Going::Group(position),
            Row::Item(position) => Going::Item(position),
        })
    };
    let mut rows: Vec<Going> = group(&alone).collect();
    if !along.is_empty() {
        rows.push(Going::Along);
        rows.extend(group(&along));
    }
    rows
}
