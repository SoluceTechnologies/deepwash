use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, ScopedJoinHandle};
use std::time::Instant;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{CancelToken, Plan, ScanEvent, Tool};
use deepwash_core::platform::{Dirs, free_space, total_space};

use super::search::SearchArguments;
use crate::cli::ItemChoice;
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_overview_as_document;
use crate::out::text::describe_overview;
use crate::run::{Findings, Observer, Results};

pub struct ToolReport {
    pub tool: Tool,
    pub outcome: Result<Findings, Failure>,
}

pub struct OverviewReport {
    pub tools: Vec<ToolReport>,
    pub free_space: Option<u64>,
    pub total_space: Option<u64>,
}

enum Heard {
    Detail(String),
    Waiting(String),
}

struct Listener(Sender<Heard>);

impl Observer for Listener {
    fn note_detail(&mut self, detail: &str) {
        let _ = self.0.send(Heard::Detail(detail.into()));
    }

    fn note_waiting(&mut self, awaited: &str) {
        let _ = self.0.send(Heard::Waiting(awaited.into()));
    }

    fn note_found(&mut self, _event: &ScanEvent) {}

    fn follow_removal(
        &mut self,
        _plan: &Plan,
        _cancel: &CancelToken,
        _events: &Receiver<ApplyEvent>,
    ) -> Results {
        Results::new()
    }
}

pub fn show_overview(cancel: &CancelToken, console: &mut Console) -> Result<Exit, Failure> {
    let dirs = Dirs::from_env().map_err(Failure::usage)?;
    let report = OverviewReport {
        tools: search_every_tool(cancel, console),
        free_space: free_space(&dirs.home).ok(),
        total_space: total_space(&dirs.home).ok(),
    };
    if cancel.is_cancelled() {
        return Err(Failure::new(Exit::Cancelled, "cancelled"));
    }
    for warning in report.list_warnings() {
        console.warn(warning);
    }
    let exit = report.judge();
    if !console.writes_json {
        let text = describe_overview(&report, console.painter);
        return Ok(console.deliver(&text, exit));
    }
    for (tool, failure) in report.iterate_failures() {
        console.warn(&format!("{}: {}", tool.name(), failure.message));
    }
    let document = describe_overview_as_document(&report);
    Ok(console.deliver_document(&document, exit))
}

fn search_every_tool(cancel: &CancelToken, console: &mut Console) -> Vec<ToolReport> {
    let (sender, heard) = mpsc::channel();
    thread::scope(|scope| {
        let start = |tool: Tool| {
            let listener = Listener(sender.clone());
            let search = move || search_one_tool(tool, listener, cancel);
            let name = format!("deepwash-{}", tool.name());
            let started = thread::Builder::new()
                .name(name)
                .spawn_scoped(scope, search);
            (tool, started)
        };
        let searches: Vec<_> = Tool::IN_THE_OVERVIEW.iter().copied().map(start).collect();
        drop(sender);
        for heard in heard {
            match heard {
                Heard::Detail(detail) => console.detail(&detail),
                Heard::Waiting(awaited) => console.tell(&format!("{awaited}\n")),
            }
        }
        let finish = |(tool, started): (Tool, std::io::Result<_>)| {
            let outcome = started
                .map_err(|error| fail(&format!("a thread could not be started: {error}")))
                .and_then(wait_for_search);
            ToolReport { tool, outcome }
        };
        searches.into_iter().map(finish).collect()
    })
}

fn wait_for_search(
    search: ScopedJoinHandle<Result<Findings, Failure>>,
) -> Result<Findings, Failure> {
    let stopped = |_| Err(fail("the scan stopped, which is a defect in Deepwash"));
    search.join().unwrap_or_else(stopped)
}

fn fail(problem: &str) -> Failure {
    Failure::new(Exit::SomeFailed, format!("{problem}. Try again"))
}

fn search_one_tool(
    tool: Tool,
    mut listener: Listener,
    cancel: &CancelToken,
) -> Result<Findings, Failure> {
    let started = Instant::now();
    let arguments = SearchArguments::default();
    let found = arguments.search(tool, &ItemChoice::default(), &mut listener, cancel);
    let elapsed = started.elapsed().as_secs_f64();
    listener.note_detail(&format!("{} answered in {elapsed:.3} s", tool.name()));
    found.map(|(_, findings)| findings)
}

impl OverviewReport {
    pub fn iterate_findings(&self) -> impl Iterator<Item = &Findings> {
        let tools = self.tools.iter();
        tools.filter_map(|report| report.outcome.as_ref().ok())
    }

    pub fn iterate_failures(&self) -> impl Iterator<Item = (Tool, &Failure)> {
        let tools = self.tools.iter();
        tools.filter_map(|report| Some((report.tool, report.outcome.as_ref().err()?)))
    }

    pub fn list_warnings(&self) -> Vec<&str> {
        let mut warnings: Vec<&str> = Vec::new();
        for warning in self.iterate_findings().flat_map(|found| &found.warnings) {
            if !warnings.contains(&warning.as_str()) {
                warnings.push(warning);
            }
        }
        warnings
    }

    fn judge(&self) -> Exit {
        if self.iterate_findings().next().is_some() {
            return Exit::Success;
        }
        let last = self.iterate_failures().last();
        last.map_or(Exit::Success, |(_, failure)| failure.exit)
    }
}
