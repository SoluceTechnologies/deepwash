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
const FOR_EVERY_ACCOUNT: &str = "This removes the program for every account of this computer.\n";
const QUESTION: &str = "Permanently remove what is listed above? [y/N] ";
const STATE_OF_ROOT: &str = if cfg!(target_os = "macos") {
    "/var/root/Library/Logs/deepwash"
} else {
    "/root/.local/state/deepwash"
};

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
    if cfg!(unix) && !report.is_root {
        text.push_str(&format!(
            "If you ran 'sudo deepwash docker', its history and its lock stay. To remove them, run: sudo rm -r {STATE_OF_ROOT}\n"
        ));
    }
    if report.leaves_touch_id_on {
        text.push_str(TOUCH_ID_STAYS);
    }
    text.push_str(&describe_what_is_left(report));
    text.push('\n');
    text
}

pub fn write_question_about_deepwash(report: &RemoveReport) -> String {
    let is_for_everybody = match &report.shown.program {
        OwnProgram::Package { needs_password, .. } => *needs_password || report.is_root,
        OwnProgram::File { .. } | OwnProgram::ByHand { .. } => false,
    };
    let for_everybody = if is_for_everybody {
        FOR_EVERY_ACCOUNT
    } else {
        ""
    };
    format!("{for_everybody}{QUESTION}")
}

fn describe_what_is_left(report: &RemoveReport) -> String {
    let shown = &report.shown;
    let mut steps = Vec::new();
    if is_program_there(report) {
        let what_to_do = shown.program.say_what_to_do();
        steps.push(format!("The program: {}", clean_text(what_to_do.as_ref())));
    }
    for other in &shown.other_programs {
        let other = show(other);
        steps.push(format!(
            "Another Deepwash is installed, '{other}'. Remove it too"
        ));
    }
    if steps.is_empty() {
        return String::new();
    }
    let places = shown.only_without_a_program.iter();
    let places: String = places
        .map(|place| format!("\n       {}", show(place)))
        .collect();
    if !places.is_empty() {
        steps.push(format!("After that, and not before, delete:{places}"));
    }
    let numbered = steps.iter().enumerate();
    let numbered = numbered.map(|(index, step)| format!("  {}. {step}\n", index + 1));
    format!(
        "\nLeft for you, in this order, because a program that stays needs its settings and its keep list:\n{}",
        numbered.collect::<String>()
    )
}

fn is_program_there(report: &RemoveReport) -> bool {
    let program = &report.shown.program;
    let is_by_hand = matches!(program, OwnProgram::ByHand { .. });
    let steps = report.steps.iter().flatten();
    let mut failed = steps.filter(|step| step.problem.is_some());
    is_by_hand || failed.any(|step| Some(step.place.as_path()) == program.file())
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
        OwnProgram::ByHand { file, .. } => {
            let file = file.as_deref().map_or("not known".into(), show);
            format!("  {file}\n    stays, and is left for you: see below\n")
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
    text.push_str(&describe_what_is_left(report));
    text
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
