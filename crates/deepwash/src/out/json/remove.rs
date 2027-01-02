use std::path::{Path, PathBuf};

use deepwash_core::exec::{OwnFile, OwnFileKind, OwnProgram, Step};
use deepwash_core::sanitize::escape_text;
use serde::Serialize;

use super::Document;
use super::document::ErrorEntry;
use crate::cli::Global;
use crate::commands::RemoveReport;
use crate::exit::Exit;

#[derive(Debug, Serialize)]
pub struct OwnRemovalEntry {
    pub files: Vec<OwnFileEntry>,
    pub staying: Vec<StayingEntry>,
    pub program: ProgramEntry,
    pub other_programs: Vec<String>,
    pub only_without_a_program: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct OwnFileEntry {
    pub path: String,
    pub kind: &'static str,
    pub removed: bool,
}

#[derive(Debug, Serialize)]
pub struct StayingEntry {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct ProgramEntry {
    pub path: Option<String>,
    pub manager: Option<&'static str>,
    pub command: Option<String>,
    pub what_to_do: Option<String>,
    pub why_not_removed: Option<String>,
    pub removed: bool,
}

pub fn describe_own_removal_as_document(
    report: &RemoveReport,
    global: &Global,
    exit: Exit,
) -> Document {
    let steps: Vec<&Step> = report.steps.iter().flatten().collect();
    let files = report.shown.files.iter();
    let staying = report.shown.staying.iter().map(|staying| StayingEntry {
        path: show(&staying.path),
        reason: staying.reason.clone(),
    });
    let entry = OwnRemovalEntry {
        files: files.map(|file| describe_file(file, &steps)).collect(),
        staying: staying.collect(),
        program: describe_program(&report.shown.program, &steps),
        other_programs: show_all(&report.shown.other_programs),
        only_without_a_program: show_all(&report.shown.only_without_a_program),
    };
    let problems = steps.iter().filter_map(|step| {
        Some(ErrorEntry {
            id: Some(show(&step.place)),
            message: step.problem.clone()?,
        })
    });
    Document {
        dry_run: Some(!global.may_remove()),
        cancelled: exit == Exit::Cancelled,
        errors: problems.collect(),
        own_removal: Some(entry),
        ..Document::new(Some("remove"))
    }
}

fn describe_file(file: &OwnFile, steps: &[&Step]) -> OwnFileEntry {
    let kind = match file.kind() {
        OwnFileKind::Settings => "settings",
        OwnFileKind::LastTotals => "last_totals",
        OwnFileKind::Working | OwnFileKind::Lock => "working",
        OwnFileKind::History => "history",
    };
    OwnFileEntry {
        path: show(file.path()),
        kind,
        removed: is_gone(file.path(), steps),
    }
}

fn describe_program(program: &OwnProgram, steps: &[&Step]) -> ProgramEntry {
    let (file, manager, command, advice) = match program {
        OwnProgram::File { file, .. } => (Some(file), None, None, None),
        OwnProgram::Package {
            file,
            manager,
            command,
            ..
        } => (Some(file), Some(*manager), Some(command.clone()), None),
        OwnProgram::ByHand { file, advice } => (file.as_ref(), None, None, Some(advice)),
    };
    ProgramEntry {
        removed: file.is_some_and(|file| is_gone(file, steps)),
        path: file.map(|file| show(file)),
        manager,
        command,
        what_to_do: advice.map(|advice| advice.what_to_do.clone()),
        why_not_removed: advice.map(|advice| advice.why.clone()),
    }
}

fn is_gone(path: &Path, steps: &[&Step]) -> bool {
    steps
        .iter()
        .any(|step| step.place == path && step.problem.is_none())
}

fn show_all(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| show(path)).collect()
}

fn show(path: &Path) -> String {
    escape_text(path.as_os_str())
}
