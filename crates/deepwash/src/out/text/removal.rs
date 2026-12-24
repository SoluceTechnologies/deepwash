use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::out::words::{say_count, say_size};
use crate::run::ItemResult;

pub fn describe_result(id: &str, result: &ItemResult, painter: Painter) -> String {
    let (word, colour, reason) = match &result.outcome {
        Outcome::Removed => ("removed", Colour::Green, None),
        Outcome::Trashed => ("moved to the trash", Colour::Green, None),
        Outcome::Skipped(reason) => ("skipped", Colour::Yellow, Some(reason)),
        Outcome::Failed(reason) => ("failed", Colour::Red, Some(reason)),
    };
    let word = painter.paint(colour, &format!("{word:<7}"));
    let id = clean_text(id.as_ref());
    match reason {
        None => format!("{word}  {id}  {}\n", say_size(Size::Exact(result.bytes))),
        Some(reason) => format!("{word}  {id}\n         {}\n", clean_text(reason.as_ref())),
    }
}

pub fn describe_report(report: &Report) -> String {
    let removed = usize::try_from(report.removed + report.trashed).unwrap_or(usize::MAX);
    let mut text = format!(
        "\nRemoved {}, {}. Skipped: {}. Failed: {}.\n",
        say_count(removed, "item"),
        say_size(Size::Exact(report.reported_bytes)),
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
