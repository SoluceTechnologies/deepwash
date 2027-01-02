use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use super::plan::describe_notes;
use crate::commands::{OverviewReport, ToolReport};
use crate::exit::Failure;
use crate::out::words::{describe_tool, find_width, name_tool, say_count, say_size};
use crate::run::{Counted, Summary};

pub const COULD_BE_FREED: &str = "could be freed";
pub const TICKED: &str = "selected";
pub const FREE_SPACE: &str = "Free space on the disk of your home folder:";
const LABEL_WIDTH: usize = COULD_BE_FREED.len();

pub fn describe_overview(report: &OverviewReport, painter: Painter) -> String {
    let tools = report.tools.iter();
    let mut text: String = tools.map(|tool| describe_report(tool, painter)).collect();
    if let Some(free) = report.free_space {
        let free = say_size(Size::Exact(free));
        text.push_str(&format!("{FREE_SPACE} {free}\n"));
    }
    text.push_str(
        "The selected items are what --apply would remove, with 'deepwash clean', 'deepwash docker', 'deepwash installer' or 'deepwash purge'.\nNothing was removed. Without --apply, these commands only list the items and say why each is selected or not.\n",
    );
    text
}

fn describe_report(report: &ToolReport, painter: Painter) -> String {
    let name = name_tool(report.tool);
    let findings = match &report.outcome {
        Ok(findings) => findings,
        Err(failure) => {
            let title = painter.paint(Colour::Red, &say_problem(name, failure));
            let lines = failure.message.lines();
            let lines = lines.map(|line| format!("  {}\n", clean_text(line.as_ref())));
            return format!("{title}\n{}\n", lines.collect::<String>());
        }
    };
    let name = painter.paint(Colour::Bold, name);
    let about = describe_tool(report.tool);
    let summary = Summary::read(findings);
    let rows = [
        (COULD_BE_FREED, summary.could_be_freed),
        (TICKED, summary.ticked),
    ];
    let width = find_width(rows.iter().map(|(_, counted)| say_size(counted.size)));
    let write = |(label, counted): (&str, Counted)| {
        let (size, count) = (say_size(counted.size), say_count(counted.items, "item"));
        format!("  {label:<LABEL_WIDTH$}  {size:>width$}  {count}\n")
    };
    let rows: String = rows.map(write).concat();
    let notes = describe_notes(findings);
    let notes: String = notes.lines().map(|note| format!("  {note}\n")).collect();
    format!("{name}  {about}\n{rows}{notes}\n")
}

pub fn say_problem(name: &str, failure: &Failure) -> String {
    format!("{name}: {}", failure.in_short)
}
