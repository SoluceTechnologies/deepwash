mod place;

use deepwash_core::journal::{History, RunRecord};
use deepwash_core::units::format_date;

pub use place::{Heights, Place};

use crate::out::text::{
    Painter, list_results_of_run, name_run, name_tool_of_run, say_unreadable_lines,
};
use crate::out::words::AT_LEAST;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLine {
    pub date: String,
    pub tool: String,
    pub results: String,
    pub title: String,
}

impl RunLine {
    fn describe(run: &RunRecord) -> Self {
        let mut results = list_results_of_run(run, Painter::with_signs(AT_LEAST));
        let title = format!("{}: {}", name_run(run), results.join(", "));
        let what_did_not_go = results.split_off(1);
        let results = what_did_not_go.into_iter().chain(results);
        let date = format_date(run.started);
        Self {
            date: date.trim_end_matches(" UTC").into(),
            tool: name_tool_of_run(run),
            results: results.collect::<Vec<_>>().join(", "),
            title,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadHistory {
    pub lines: Vec<RunLine>,
    pub runs: Vec<RunRecord>,
    pub note: Option<String>,
}

impl From<History> for ReadHistory {
    fn from(history: History) -> Self {
        let runs = history.runs.iter();
        Self {
            lines: runs.map(RunLine::describe).collect(),
            note: say_unreadable_lines(&history),
            runs: history.runs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenedRun {
    pub run: usize,
    pub place: Place,
}

#[derive(Debug, Default)]
pub struct HistoryPage {
    pub is_reading: bool,
    pub outcome: Option<Result<ReadHistory, String>>,
    pub cursor: usize,
    pub first_row: usize,
    pub opened: Option<OpenedRun>,
}

impl HistoryPage {
    pub fn find_history(&self) -> Option<&ReadHistory> {
        self.outcome.as_ref()?.as_ref().ok()
    }

    pub fn count_runs(&self) -> usize {
        self.find_history().map_or(0, |history| history.runs.len())
    }

    pub fn find_opened(&self) -> Option<(&RunLine, &RunRecord, Place)> {
        let OpenedRun { run, place } = self.opened?;
        let history = self.find_history()?;
        Some((history.lines.get(run)?, history.runs.get(run)?, place))
    }

    pub fn take_history(&mut self, outcome: Result<ReadHistory, String>) -> Option<ReadHistory> {
        let name_at = |page: &Self, run: usize| {
            let run = page.find_history()?.runs.get(run)?;
            Some(run.run.clone())
        };
        let pointed = name_at(self, self.cursor);
        let opened = self.opened.and_then(|opened| name_at(self, opened.run));
        self.is_reading = false;
        let earlier = self.outcome.replace(outcome);
        let find = |name: Option<String>| {
            let name = name?;
            let mut runs = self.find_history()?.runs.iter();
            runs.position(|run| run.run == name)
        };
        let (pointed, opened) = (find(pointed), find(opened));
        self.cursor = pointed.unwrap_or_default();
        self.opened = self.opened.zip(opened).map(|(before, run)| OpenedRun {
            run,
            place: before.place,
        });
        earlier?.ok()
    }

    pub fn move_cursor(&mut self, distance: isize) {
        let last = self.count_runs().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(distance).min(last);
    }

    pub fn open_run_at_cursor(&mut self) {
        if self.cursor < self.count_runs() {
            self.opened = Some(OpenedRun {
                run: self.cursor,
                place: Place::default(),
            });
        }
    }

    pub fn keep_cursor_in_sight(&mut self, height: usize) {
        let highest_first_row = self.count_runs().saturating_sub(height);
        if self.cursor >= self.first_row.saturating_add(height) {
            self.first_row = (self.cursor + 1).saturating_sub(height);
        }
        self.first_row = self.first_row.min(self.cursor).min(highest_first_row);
    }
}
