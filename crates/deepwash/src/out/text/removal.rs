use std::path::Path;

use deepwash_core::exec::{Report, StillThere};
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::out::way_out::WayOut;
use crate::run::ItemResult;

const INDENT: &str = "         ";
const AFTER_THE_TRASH: &str =
    "That space is free when the Trash is emptied. Until then, your file manager can put it back.";
pub const WHAT_WAS_NOT_LOOKED_AT: &str =
    "What the application left behind could not be looked at again";
const LATER_TO_THE_TRASH: &str =
    "To remove it later, move it to the Trash in 'deepwash analyze'.\n";
const IN_THE_TRASH: &str = "in the Trash";

pub fn describe_result(
    id: &str,
    label: Option<&str>,
    result: &ItemResult,
    (way_out, painter): (WayOut, Painter),
) -> String {
    let (word, reason) = name_outcome(&result.outcome, way_out);
    let colour = match &result.outcome {
        Outcome::Removed | Outcome::Trashed => Colour::Green,
        Outcome::Skipped(_) => Colour::Yellow,
        Outcome::Failed(_) => Colour::Red,
    };
    let word = painter.paint(colour, &format!("{word:<7}"));
    let name = clean_text(label.unwrap_or(id).as_ref());
    let mut text = match reason {
        None if way_out.is_about_tasks() => format!("{word}  {name}\n"),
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

pub fn name_outcome(outcome: &Outcome, way_out: WayOut) -> (&'static str, Option<&str>) {
    match outcome {
        Outcome::Removed => (way_out.say_done(), None),
        Outcome::Trashed => ("trashed", None),
        Outcome::Skipped(reason) => ("skipped", Some(reason)),
        Outcome::Failed(reason) => ("failed", Some(reason)),
    }
}

pub fn describe_report(report: &Report, way_out: WayOut, painter: Painter) -> String {
    let count = |items: u32| way_out.count(usize::try_from(items).unwrap_or(usize::MAX));
    let names_the_removal = match way_out {
        WayOut::ForGood | WayOut::InTwoWays => true,
        WayOut::ToTheTrash => report.removed > 0,
        WayOut::ByTasks => false,
    };
    let mut sentences = Vec::new();
    if way_out.is_about_tasks() {
        sentences.push(format!("Done: {}.", count(report.removed)));
    } else if names_the_removal {
        let freed = painter.write_size(report.freed);
        sentences.push(format!("Removed {}, {freed}.", count(report.removed)));
    }
    if report.trashed > 0 {
        let place = report.in_trash_at.as_deref();
        let place = place.map(|place| format!(" at {}", clean_text(place.as_os_str())));
        sentences.push(format!(
            "Moved to the Trash{}: {}, {}. {AFTER_THE_TRASH}",
            place.unwrap_or_default(),
            count(report.trashed),
            painter.write_size(report.in_trash)
        ));
    } else if sentences.is_empty() {
        let is_certain = report.freed == Size::Exact(0);
        let sentence = if is_certain {
            "Nothing was moved to the Trash."
        } else {
            "It is not certain what was moved to the Trash. Look there."
        };
        sentences.push(sentence.into());
    }
    if let Some(first) = sentences.first_mut() {
        first.push_str(&format!(
            " Skipped: {}. Failed: {}.",
            report.skipped, report.failed
        ));
    }
    let mut text = format!("\n{}\n", sentences.join("\n"));
    for label in &report.changed_on_the_way {
        let label = clean_text(label.as_ref());
        text.push_str(&format!(
            "Something in '{label}' changed while it was moved. It is whole in the Trash: look at it there before you empty the Trash.\n"
        ));
    }
    for label in &report.not_looked_at_again {
        let label = clean_text(label.as_ref());
        text.push_str(&format!(
            "'{label}' could not be looked at again in the Trash, so nobody knows whether something in it changed while it was moved. Look at it there before you empty the Trash.\n"
        ));
    }
    if let Some(gain) = report.free_space_gain.filter(|_| names_the_removal) {
        let direction = if gain < 0 { "less" } else { "more" };
        let bytes = painter.write_size(Size::Exact(gain.unsigned_abs()));
        text.push_str(&format!(
            "The disk has {bytes} {direction} free space than before, other programs included.\n"
        ));
    }
    for application in &report.restart_needed_by {
        let application = clean_text(application.as_ref());
        text.push_str(&format!(
            "Restart the computer to finish the removal of '{application}'.\n"
        ));
    }
    text.extend(report.still_there.iter().map(say_what_is_still_there));
    text.push_str(advise_about_what_is_still_there(report));
    if report.cancelled {
        text.push_str(if way_out.is_about_tasks() {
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

fn say_what_is_still_there(still_there: &StillThere) -> String {
    let show = |path: &Path| clean_text(path.as_os_str());
    match still_there {
        StillThere::NotSelected(path) => {
            format!("Still there, and not selected: {}\n", show(path))
        }
        StillThere::Refused { path, reason } => {
            let reason = clean_text(reason.as_ref());
            format!("Still there: {}, because {reason}\n", show(path))
        }
        StillThere::NotShown(path) => format!(
            "Still there, and not in the list before: {}. Look at it before you remove it\n",
            show(path)
        ),
        StillThere::NotLookedAt(problem) => {
            format!(
                "{WHAT_WAS_NOT_LOOKED_AT}: {}\n",
                clean_text(problem.as_ref())
            )
        }
    }
}

fn advise_about_what_is_still_there(report: &Report) -> &'static str {
    let mut still_there = report.still_there.iter();
    let has_a_place = still_there.any(|one| !matches!(one, StillThere::NotLookedAt(_)));
    if has_a_place && !cfg!(windows) {
        LATER_TO_THE_TRASH
    } else {
        ""
    }
}

#[cfg(test)]
mod tests;
