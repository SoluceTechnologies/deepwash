use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::out::wording::Wording;
use crate::out::words::say_count;
use crate::run::ItemResult;

const INDENT: &str = "         ";
const IN_THE_TRASH: &str = "in the Trash";

pub fn describe_result(
    id: &str,
    label: Option<&str>,
    result: &ItemResult,
    (wording, painter): (Wording, Painter),
) -> String {
    let (word, reason) = name_outcome(&result.outcome, wording);
    let colour = match &result.outcome {
        Outcome::Removed | Outcome::Trashed => Colour::Green,
        Outcome::Skipped(_) => Colour::Yellow,
        Outcome::Failed(_) => Colour::Red,
    };
    let word = painter.paint(colour, &format!("{word:<7}"));
    let name = clean_text(label.unwrap_or(id).as_ref());
    let mut text = match reason {
        None if wording.is_about_tasks() => format!("{word}  {name}\n"),
        None => format!("{word}  {name}  {}\n", say_what_it_freed(result, painter)),
        Some(_) => format!("{word}  {name}\n"),
    };
    let id = label.map(|_| id);
    for line in id.into_iter().chain(reason) {
        text.push_str(&format!("{INDENT}{}\n", clean_text(line.as_ref())));
    }
    text
}

pub fn say_what_it_freed(result: &ItemResult, painter: Painter) -> String {
    match result.outcome {
        Outcome::Trashed => IN_THE_TRASH.into(),
        Outcome::Removed | Outcome::Skipped(_) | Outcome::Failed(_) => {
            painter.write_size(result.freed)
        }
    }
}

pub fn name_outcome(outcome: &Outcome, wording: Wording) -> (&'static str, Option<&str>) {
    match outcome {
        Outcome::Removed => (wording.say_done(), None),
        Outcome::Trashed => ("trashed", None),
        Outcome::Skipped(reason) => ("skipped", Some(reason)),
        Outcome::Failed(reason) => ("failed", Some(reason)),
    }
}

pub fn describe_report(report: &Report, wording: Wording, painter: Painter) -> String {
    let removed = usize::try_from(report.removed).unwrap_or(usize::MAX);
    let count = wording.count(removed);
    let mut text = if wording.is_about_tasks() {
        format!(
            "\nDone: {count}. Skipped: {}. Failed: {}.\n",
            report.skipped, report.failed
        )
    } else {
        say_what_was_removed(report, &count, painter)
    };
    if report.trashed > 0 {
        let trashed = usize::try_from(report.trashed).unwrap_or(usize::MAX);
        let place = report.in_trash_at.as_deref();
        let place = place.map(|place| format!(" at {}", clean_text(place.as_os_str())));
        text.push_str(&format!(
            "Moved to the Trash{}: {}, {}. That space is free when the Trash is emptied.\n",
            place.unwrap_or_default(),
            say_count(trashed, "item"),
            painter.write_size(report.in_trash)
        ));
    }
    if let Some(gain) = report.free_space_gain.filter(|_| !wording.is_about_tasks()) {
        let direction = if gain < 0 { "less" } else { "more" };
        let bytes = painter.write_size(Size::Exact(gain.unsigned_abs()));
        text.push_str(&format!(
            "The disk has {bytes} {direction} free space than before, other programs included.\n"
        ));
    }
    if report.cancelled {
        text.push_str(if wording.is_about_tasks() {
            "Cancelled: the tasks that had not started were left alone.\n"
        } else {
            "Cancelled: the items that had not started were left alone.\n"
        });
    }
    if let Some(problem) = &report.journal_failure {
        text.push_str(&format!(
            "The history is incomplete: {}.\n",
            clean_text(problem.as_ref())
        ));
    }
    text
}

fn say_what_was_removed(report: &Report, count: &str, painter: Painter) -> String {
    format!(
        "\nRemoved {count}, {}. Skipped: {}. Failed: {}.\n",
        painter.write_size(report.freed),
        report.skipped,
        report.failed
    )
}

#[cfg(test)]
mod tests;
