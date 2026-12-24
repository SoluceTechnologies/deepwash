use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::out::words::{say_count, say_size};
use crate::run::ItemResult;

const INDENT: &str = "         ";

pub fn describe_result(
    id: &str,
    label: Option<&str>,
    result: &ItemResult,
    painter: Painter,
) -> String {
    let (word, reason) = name_outcome(&result.outcome);
    let colour = match &result.outcome {
        Outcome::Removed | Outcome::Trashed => Colour::Green,
        Outcome::Skipped(_) => Colour::Yellow,
        Outcome::Failed(_) => Colour::Red,
    };
    let word = painter.paint(colour, &format!("{word:<7}"));
    let name = clean_text(label.unwrap_or(id).as_ref());
    let mut text = match reason {
        None => format!("{word}  {name}  {}\n", say_size(result.freed)),
        Some(_) => format!("{word}  {name}\n"),
    };
    let id = label.map(|_| id);
    for line in id.into_iter().chain(reason) {
        text.push_str(&format!("{INDENT}{}\n", clean_text(line.as_ref())));
    }
    text
}

pub fn name_outcome(outcome: &Outcome) -> (&'static str, Option<&str>) {
    match outcome {
        Outcome::Removed => ("removed", None),
        Outcome::Trashed => ("moved to the trash", None),
        Outcome::Skipped(reason) => ("skipped", Some(reason)),
        Outcome::Failed(reason) => ("failed", Some(reason)),
    }
}

pub fn describe_report(report: &Report) -> String {
    let removed = usize::try_from(report.removed + report.trashed).unwrap_or(usize::MAX);
    let mut text = format!(
        "\nRemoved {}, {}. Skipped: {}. Failed: {}.\n",
        say_count(removed, "item"),
        say_size(report.freed),
        report.skipped,
        report.failed
    );
    if let Some(gain) = report.free_space_gain {
        let direction = if gain < 0 { "less" } else { "more" };
        let bytes = say_size(Size::Exact(gain.unsigned_abs()));
        text.push_str(&format!(
            "The disk has {bytes} {direction} free space than before, other programs included.\n"
        ));
    }
    if report.cancelled {
        text.push_str("Cancelled: the items that had not started were left alone.\n");
    }
    if let Some(problem) = &report.journal_failure {
        text.push_str(&format!(
            "The history is incomplete: {}.\n",
            clean_text(problem.as_ref())
        ));
    }
    text
}

#[cfg(test)]
mod tests;
