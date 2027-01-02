use std::ops::Add;

use deepwash_core::journal::{History, ItemRecord, Outcome, RunRecord};
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::units::format_date;

use super::Painter;
use super::painter::Colour;
use super::removal::describe_result;
use crate::out::way_out::WayOut;
use crate::out::words::say_count;
use crate::run::ItemResult;

const CONTAINER_TOOL: &str = "docker";

pub const NO_REMOVAL_YET: &str = "No removal was recorded yet.";

pub fn describe_history(history: &History, painter: Painter) -> String {
    let mut text = String::new();
    if history.runs.is_empty() {
        text.push_str(&format!("{NO_REMOVAL_YET}\n"));
    }
    let runs = history.runs.iter().map(|run| describe_run(run, painter));
    text.push_str(&runs.collect::<Vec<_>>().join("\n"));
    if let Some(note) = say_unreadable_lines(history) {
        text.push_str(&format!("\nNote: {note}\n"));
    }
    text
}

pub fn say_unreadable_lines(history: &History) -> Option<String> {
    let lines = say_count(history.unreadable_lines, "line");
    (history.unreadable_lines > 0).then(|| {
        format!("{lines} of the journal could not be read, so this history is incomplete.")
    })
}

fn describe_run(run: &RunRecord, painter: Painter) -> String {
    let title = painter.paint(Colour::Bold, &name_run(run));
    let items = run.items.iter().map(|item| describe_record(item, painter));
    format!(
        "{title}: {}\n{}",
        list_results_of_run(run, painter).join(", "),
        items.collect::<String>()
    )
}

pub fn name_run(run: &RunRecord) -> String {
    format!("{}, {}", format_date(run.started), name_tool_of_run(run))
}

pub fn name_tool_of_run(run: &RunRecord) -> String {
    let tool = run.items.first().map_or("", |item| &item.tool);
    clean_text(tool.as_ref())
}

pub fn list_results_of_run(run: &RunRecord, painter: Painter) -> Vec<String> {
    let count = |is_counted: fn(&ItemRecord) -> bool| {
        let items = run.items.iter();
        items.filter(|item| is_counted(item)).count()
    };
    let removed = count(|item| matches!(item.outcome, Some(Outcome::Removed)));
    let freed = run.items.iter().map(|item| item.freed);
    let freed = freed.fold(Size::Exact(0), Size::add);
    let trashed = count(|item| matches!(item.outcome, Some(Outcome::Trashed)));
    let is_about_the_removed = removed > 0 || trashed == 0 || freed != Size::Exact(0);
    let way_out = run.items.first();
    let way_out = way_out.map(|item| WayOut::of_recorded(&item.tool));
    let way_out = way_out.unwrap_or_default();
    let removed = match (removed, freed) {
        (0, _) if way_out.is_about_tasks() => "did nothing".into(),
        _ if way_out.is_about_tasks() => format!("did {}", way_out.count(removed)),
        (0, Size::Exact(0)) => "removed nothing".into(),
        (0, unsure) if unsure.known_bytes() == 0 => "removed: not known".into(),
        _ => format!(
            "removed {}, {}",
            say_count(removed, "item"),
            painter.write_size(freed)
        ),
    };
    let mut totals = Vec::from_iter(is_about_the_removed.then_some(removed));
    for (count, word) in [
        (trashed, "trashed"),
        (
            count(|item| matches!(item.outcome, Some(Outcome::Skipped(_)))),
            "skipped",
        ),
        (
            count(|item| matches!(item.outcome, Some(Outcome::Failed(_)))),
            "failed",
        ),
        (count(ItemRecord::is_interrupted), "not finished"),
    ] {
        if count > 0 {
            totals.push(format!("{word} {count}"));
        }
    }
    totals
}

pub fn describe_record(item: &ItemRecord, painter: Painter) -> String {
    let has_a_name = item.tool == CONTAINER_TOOL || !item.command.is_empty();
    let label = has_a_name.then_some(item.label.as_str());
    let Some(outcome) = item.outcome.clone() else {
        let word = painter.paint(Colour::Red, "not finished");
        let id = clean_text(item.id.as_ref());
        let name = label.map_or(id.clone(), |label| {
            format!("{}\n         {id}", clean_text(label.as_ref()))
        });
        return format!(
            "{word}  {name}\n         Deepwash was stopped, is still at work or could not write the journal any more, so part or all of it may be gone\n"
        );
    };
    let freed = item.freed;
    let way_out = WayOut::of_recorded(&item.tool);
    let result = ItemResult { outcome, freed };
    describe_result(&item.id, label, &result, (way_out, painter))
}
