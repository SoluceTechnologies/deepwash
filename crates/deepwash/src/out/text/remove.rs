use std::path::Path;

use deepwash_core::exec::{OwnFileKind, OwnProgram};
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::commands::RemoveReport;

const GROUPS: [(&str, &[OwnFileKind]); 4] = [
    ("Settings", &[OwnFileKind::Settings]),
    ("Totals of the last scan", &[OwnFileKind::LastTotals]),
    (
        "Locks and working files",
        &[OwnFileKind::Working, OwnFileKind::Lock],
    ),
    (
        "History of what the previous runs removed",
        &[OwnFileKind::History],
    ),
];
const TOUCH_ID_STAYS: &str = "Touch ID for sudo stays on, and works without Deepwash. To turn it off, run 'deepwash touchid disable --apply' first.\n";
const WHAT_ELSE_STAYS: &str = "The folders of Deepwash go when they are empty. A completion script that you made yourself stays.\n";

pub fn describe_own_removal(report: &RemoveReport, painter: Painter) -> String {
    let title = |text: &str| format!("{}\n", painter.paint(Colour::Bold, text));
    let mut text = String::new();
    for (name, kinds) in GROUPS {
        let files = report.shown.files.iter();
        let files = files.filter(|file| kinds.contains(&file.kind()));
        let lines: String = files
            .map(|file| format!("  {}\n", show(file.path())))
            .collect();
        if !lines.is_empty() {
            text.push_str(&format!("{}{lines}", title(name)));
        }
    }
    text.push_str(&title("Program"));
    text.push_str(&describe_program(&report.shown.program));
    if !report.shown.staying.is_empty() {
        text.push_str(&title("Stays"));
    }
    for staying in &report.shown.staying {
        let reason = clean_text(staying.reason.as_ref());
        text.push_str(&format!("  {}\n    {reason}\n", show(&staying.path)));
    }
    text.push_str(&format!("\n{WHAT_ELSE_STAYS}"));
    if report.leaves_touch_id_on {
        text.push_str(TOUCH_ID_STAYS);
    }
    text.push('\n');
    text
}

fn describe_program(program: &OwnProgram) -> String {
    match program {
        OwnProgram::File { file, .. } => format!("  {}\n", show(file)),
        OwnProgram::Package {
            file,
            manager,
            command,
            ..
        } => format!(
            "  {}\n    installed with {manager}. Runs: {}\n",
            show(file),
            clean_text(command.as_ref())
        ),
        OwnProgram::ByHand { file, what_to_do } => {
            let file = file.as_deref().map(|file| format!("  {}\n", show(file)));
            format!(
                "{}    stays: {}\n",
                file.unwrap_or_default(),
                clean_text(what_to_do.as_ref())
            )
        }
    }
}

pub fn describe_steps(report: &RemoveReport, painter: Painter) -> String {
    let steps = report.steps.iter().flatten();
    let mut text = String::from("\n");
    for step in steps {
        let (colour, word) = match step.problem {
            None => (Colour::Green, "removed"),
            Some(_) => (Colour::Red, "stays  "),
        };
        let word = painter.paint(colour, word);
        text.push_str(&format!("{word}  {}\n", show(&step.place)));
        if let Some(problem) = &step.problem {
            text.push_str(&format!("         {}\n", clean_text(problem.as_ref())));
        }
    }
    if let OwnProgram::ByHand { .. } = report.shown.program {
        let program = describe_program(&report.shown.program);
        text.push_str(&format!("\nThe program is left for you:\n{program}"));
    }
    text
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
