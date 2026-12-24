use std::ops::Add;

use deepwash_core::journal::{History, ItemRecord, Outcome, RunRecord};
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::units::format_date;

use super::Painter;
use super::painter::Colour;
use super::removal::describe_result;
use crate::out::words::{say_count, say_size};
use crate::run::ItemResult;

const CONTAINER_TOOL: &str = "docker";

pub fn describe_history(history: &History, painter: Painter) -> String {
    let mut text = String::new();
    if history.runs.is_empty() {
        text.push_str("No removal was recorded yet.\n");
    }
    let runs = history.runs.iter().map(|run| describe_run(run, painter));
    text.push_str(&runs.collect::<Vec<_>>().join("\n"));
    if history.unreadable_lines > 0 {
        let lines = say_count(history.unreadable_lines, "line");
        text.push_str(&format!(
            "\nNote: {lines} of the journal could not be read, so this history is incomplete.\n"
        ));
    }
    text
}

fn describe_run(run: &RunRecord, painter: Painter) -> String {
    let count = |is_counted: fn(&ItemRecord) -> bool| {
        let items = run.items.iter();
        items.filter(|item| is_counted(item)).count()
    };
    let removed = count(|item| matches!(item.outcome, Some(Outcome::Removed)));
    let freed = run.items.iter().map(|item| item.freed);
    let freed = freed.fold(Size::Exact(0), Size::add);
    let mut totals = vec![format!(
        "removed {}, {}",
        say_count(removed, "item"),
        say_size(freed)
    )];
    for (count, word) in [
        (
            count(|item| matches!(item.outcome, Some(Outcome::Trashed))),
            "moved to the trash",
        ),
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
    let tool = run.items.first().map_or("", |item| &item.tool);
    let title = format!(
        "{}, {}",
        format_date(run.started),
        clean_text(tool.as_ref())
    );
    let title = painter.paint(Colour::Bold, &title);
    let items = run.items.iter().map(|item| describe_item(item, painter));
    format!(
        "{title}: {}\n{}",
        totals.join(", "),
        items.collect::<String>()
    )
}

fn describe_item(item: &ItemRecord, painter: Painter) -> String {
    let label = Some(item.label.as_str()).filter(|_| item.tool == CONTAINER_TOOL);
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
    describe_result(&item.id, label, &ItemResult { outcome, freed }, painter)
}
