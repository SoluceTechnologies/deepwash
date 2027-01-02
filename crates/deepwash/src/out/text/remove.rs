use std::path::Path;

use deepwash_core::exec::{OwnFileKind, OwnProgram, write_with_variables};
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
const FOLDERS_GO_TOO: &str = "A folder of Deepwash goes too when nothing is left in it.\n";
const WHAT_ELSE_STAYS: &str = "A completion script that you made yourself stays.\n";
const FOR_EVERY_ACCOUNT: &str = "This removes the program for every account of this computer.\n";
const QUESTION: &str = "Permanently remove Deepwash and the files under 'Goes'? [y/N] ";
const QUESTION_WHEN_IT_STAYS: &str =
    "Remove only the files under 'Goes'? The program and its settings are left for you. [y/N] ";
const TRY_AGAIN: &str = "Run 'deepwash remove --apply' again. If that fails too,";
const NOT_IN_VERSION_ONE: &str = "Version 1.x does not know this command and does not need these files: then go on with the next step.";
const INSIDE_A_STEP: &str = "\n       ";
const STATE_OF_ROOT: &str = if cfg!(target_os = "macos") {
    "/var/root/Library/Logs/deepwash"
} else {
    "/root/.local/state/deepwash"
};

pub fn describe_own_removal(report: &RemoveReport, painter: Painter) -> String {
    let title = |text: &str| format!("{}\n", painter.paint(Colour::Bold, text));
    let shown = &report.shown;
    let (goes, stays) = (describe_what_goes(report), describe_what_stays(report));
    let mut text = String::new();
    for (name, lines) in [("Goes", goes), ("Stays", stays)] {
        if !lines.is_empty() {
            text.push_str(&format!("{}{lines}\n", title(name)));
        }
    }
    if !shown.has_nothing_to_remove() {
        text.push_str(FOLDERS_GO_TOO);
    }
    text.push_str(WHAT_ELSE_STAYS);
    if cfg!(unix) && !report.is_root {
        text.push_str(&format!(
            "If you ran 'sudo deepwash docker', its history and its lock stay. To remove them, run: sudo rm -r {STATE_OF_ROOT}\n"
        ));
    }
    text.push_str(&describe_what_is_left(report));
    text.push('\n');
    text
}

fn describe_what_goes(report: &RemoveReport) -> String {
    let program = match &report.shown.program {
        OwnProgram::File { file, .. } => format!("  The program\n    {}\n", show(file)),
        OwnProgram::Package {
            file,
            manager,
            command,
            ..
        } => format!(
            "  The program, installed with {manager}\n    {}\n    Runs: {}\n",
            show(file),
            clean_text(command.as_ref())
        ),
        OwnProgram::ByHand { .. } => String::new(),
    };
    let groups = GROUPS.iter().map(|(name, kinds)| {
        let files = report.shown.files.iter();
        let files = files.filter(|file| kinds.contains(&file.kind()));
        let lines: String = files
            .map(|file| format!("    {}\n", show(file.path())))
            .collect();
        if lines.is_empty() {
            lines
        } else {
            format!("  {name}\n{lines}")
        }
    });
    [program].into_iter().chain(groups).collect()
}

fn describe_what_stays(report: &RemoveReport) -> String {
    let program = match &report.shown.program {
        OwnProgram::ByHand { file, .. } => {
            let file = file.as_deref().map_or("its file is not known".into(), show);
            format!("  {file}\n    the program, which is left for you: see below\n")
        }
        OwnProgram::File { .. } | OwnProgram::Package { .. } => String::new(),
    };
    let files = report.shown.staying.iter().map(|staying| {
        let reason = clean_text(staying.reason.as_ref());
        format!("  {}\n    {reason}\n", show(&staying.path))
    });
    [program].into_iter().chain(files).collect()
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
    let question = match report.shown.program {
        OwnProgram::ByHand { .. } => QUESTION_WHEN_IT_STAYS,
        OwnProgram::File { .. } | OwnProgram::Package { .. } => QUESTION,
    };
    format!("{for_everybody}{question}")
}

fn describe_what_is_left(report: &RemoveReport) -> String {
    let shown = &report.shown;
    let mut steps = Vec::new();
    let what_to_do = clean_text(shown.program.say_what_to_do().as_ref());
    if let OwnProgram::ByHand { advice, .. } = &shown.program {
        let why = clean_text(advice.why.as_ref());
        let what_to_do = begin_with_a_capital(&what_to_do);
        steps.push(format!("{what_to_do}{INSIDE_A_STEP}Why: {why}"));
    } else if has_the_program_failed(report) {
        steps.push(format!("{TRY_AGAIN} {what_to_do}"));
    }
    for other in &shown.other_programs {
        let words = [
            other.to_string_lossy().into_owned(),
            "remove".into(),
            "--apply".into(),
        ];
        let command = write_with_variables(&words, &[]);
        steps.push(format!(
            "'{}' may be another Deepwash. If it is, run: {command}{INSIDE_A_STEP}{NOT_IN_VERSION_ONE}",
            show(other)
        ));
    }
    if steps.is_empty() {
        return String::new();
    }
    let places = shown.only_without_a_program.iter();
    let places: String = places
        .map(|place| format!("{INSIDE_A_STEP}{}", show(place)))
        .collect();
    if !places.is_empty() {
        steps.push(format!("Only after that, delete what Deepwash needs as long as it is there, such as your keep list:{places}"));
    }
    let numbered = steps.iter().enumerate();
    let numbered = numbered.map(|(index, step)| format!("  {}. {step}\n", index + 1));
    format!(
        "\nLeft for you, in this order:\n{}",
        numbered.collect::<String>()
    )
}

fn is_the_program_gone(report: &RemoveReport) -> bool {
    !matches!(report.shown.program, OwnProgram::ByHand { .. }) && !has_the_program_failed(report)
}

fn begin_with_a_capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter();
    let first = first.flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

fn has_the_program_failed(report: &RemoveReport) -> bool {
    let file = report.shown.program.file();
    let steps = report.steps.iter().flatten();
    let mut failed = steps.filter(|step| step.problem.is_some());
    failed.any(|step| Some(step.place.as_path()) == file)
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
    if is_the_program_gone(report) {
        text.push_str("\nThe program is gone.\n");
    }
    text.push_str(&describe_what_is_left(report));
    text
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
