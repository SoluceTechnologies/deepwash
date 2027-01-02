use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use super::plan::describe_notes;
use crate::commands::{OverviewReport, ToolReport};
use crate::exit::Failure;
use crate::out::words::{describe_tool, find_width, name_tool, say_count, say_size};
use crate::run::{Answer, Summary, Total, WHEN_THE_TRASH_FREES};

pub const COULD_BE_FREED: &str = "could be freed";
pub const TICKED: &str = "selected";
pub const TO_THE_TRASH: &str = "to the Trash";
pub const FREE_SPACE: &str = "Free space on the disk of your home folder:";
const LABEL_WIDTH: usize = COULD_BE_FREED.len();

pub fn describe_overview(report: &OverviewReport, painter: Painter) -> String {
    let read = |tool: &ToolReport| tool.outcome.as_ref().ok().map(Summary::read);
    let summaries: Vec<Option<Summary>> = report.tools.iter().map(read).collect();
    let tools = report.tools.iter().zip(&summaries);
    let mut text: String = tools
        .map(|(tool, summary)| describe_report(tool, summary.as_ref(), painter))
        .collect();
    let tools = report.tools.iter().zip(&summaries);
    let total = Total::add_up(tools.map(|(tool, summary)| (tool.tool, read_answer(tool, summary))));
    if total.is_zero() {
        text.push_str(&format!("Total: {}\n", total.explain_zero()));
    } else {
        text.push_str(&format!(
            "Total: {} {COULD_BE_FREED}, {} {TICKED}\n",
            say_size(total.could_be_freed),
            say_size(total.ticked)
        ));
    }
    if let Some(free) = report.free_space {
        let free = say_size(Size::Exact(free));
        let total = report.total_space.filter(|total| *total > 0);
        let total = total.map(|total| format!(" of {}", say_size(Size::Exact(total))));
        let total = total.unwrap_or_default();
        text.push_str(&format!("{FREE_SPACE} {free}{total}\n"));
    }
    text.push_str(
        "The selected items are what --apply would remove, with 'deepwash clean', 'deepwash docker', 'deepwash purge' or 'deepwash installer'.\nNothing was removed. Without --apply, these commands only list the items and say why each is selected or not.\n",
    );
    text
}

fn read_answer<'report>(
    report: &'report ToolReport,
    summary: &'report Option<Summary>,
) -> Answer<'report> {
    match (&report.outcome, summary) {
        (Err(failure), _) => Answer::Failed(failure),
        (Ok(_), None) => Answer::Awaited,
        (Ok(findings), Some(summary)) => Answer::Found {
            could_be_freed: &summary.could_be_freed,
            ticked: summary.ticked.size,
            why_nothing_may_go: findings.why_nothing_may_go,
        },
    }
}

fn describe_report(report: &ToolReport, summary: Option<&Summary>, painter: Painter) -> String {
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
    let rows = summary.map_or(String::new(), write_rows);
    let notes = describe_notes(findings);
    let notes: String = notes.lines().map(|note| format!("  {note}\n")).collect();
    format!("{name}  {about}\n{rows}{notes}\n")
}

fn write_rows(summary: &Summary) -> String {
    let could_be_freed = &summary.could_be_freed;
    let ticked = summary.ticked;
    let (label, end) = if could_be_freed.goes_to_the_trash {
        (TO_THE_TRASH, format!("  {WHEN_THE_TRASH_FREES}\n"))
    } else {
        (COULD_BE_FREED, String::new())
    };
    let rows = [
        (label, could_be_freed.size, could_be_freed.items),
        (TICKED, ticked.size, ticked.items),
    ];
    let width = find_width(rows.iter().map(|(_, size, _)| say_size(*size)));
    let write = |(label, size, items): (&str, Size, usize)| {
        let (size, count) = (say_size(size), say_count(items, "item"));
        format!("  {label:<LABEL_WIDTH$}  {size:>width$}  {count}\n")
    };
    format!("{}{end}", rows.map(write).concat())
}

pub fn say_problem(name: &str, failure: &Failure) -> String {
    format!("{name}: {}", failure.in_short)
}
