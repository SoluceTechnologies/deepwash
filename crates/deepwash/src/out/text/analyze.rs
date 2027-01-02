use std::time::SystemTime;

use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{BigFile, EntryKind, FolderEntry, FolderState};

use super::Painter;
use super::painter::Colour;
use crate::commands::{AnalysedEntry, AnalysedFolder, Analysis};
use crate::out::words::{find_width, say_age, say_share, write_count};

const ENTRIES_OF_A_FOLDER: usize = 20;
const FILES_OF_A_LIST: usize = 10;
const WIDTH_OF_A_SHARE: usize = 5;

struct Row {
    size: Size,
    share: String,
    name: String,
    end: String,
}

pub fn describe_analysis(analysis: &Analysis, painter: Painter) -> String {
    let folder = &analysis.folder;
    let path = clean_text(folder.path.as_os_str());
    let mut text = format!(
        "{}\n  {}\n\n",
        painter.paint(Colour::Bold, &path),
        say_total(folder, painter)
    );
    let mut rows = Vec::new();
    list_rows(folder, 0, analysis.ended, &mut rows);
    if let Some(problem) = &folder.problem {
        text.push_str(&format!(
            "  This folder could not be listed whole: {problem}\n"
        ));
    } else if folder.entries.is_empty() {
        text.push_str("  This folder is empty.\n");
    }
    text.push_str(&write_rows(&rows, painter));
    for (title, files) in [
        ("Largest files", &analysis.explored.largest),
        (
            "Largest files not changed for a year",
            &analysis.explored.oldest,
        ),
    ] {
        if files.is_empty() {
            continue;
        }
        let files = files.iter().take(FILES_OF_A_LIST);
        let rows = files.map(|file| describe_file(file, folder, analysis.ended));
        let rows: Vec<Row> = rows.collect();
        let title = painter.paint(Colour::Bold, title);
        text.push_str(&format!("\n{title}\n{}", write_rows(&rows, painter)));
    }
    if analysis.is_cancelled {
        text.push_str("\nCancelled before everything was read, so every size is at least this.\n");
    } else if !analysis.explored.is_complete {
        text.push_str("\nA part could not be read, so some sizes are at least this.\n");
    }
    text
}

fn say_total(folder: &AnalysedFolder, painter: Painter) -> String {
    format!(
        "{} in {}",
        painter.paint(Colour::Yellow, &painter.write_size(folder.facts.size)),
        write_count(folder.facts.files, "file")
    )
}

fn list_rows(folder: &AnalysedFolder, level: usize, now: SystemTime, rows: &mut Vec<Row>) {
    let indent = "  ".repeat(level);
    let (named, rest): (Vec<_>, Vec<_>) = folder
        .entries
        .iter()
        .enumerate()
        .partition(|(place, found)| *place < ENTRIES_OF_A_FOLDER || is_a_gap(&found.entry));
    for (_, AnalysedEntry { entry, inside }) in named {
        rows.push(Row {
            size: entry.size,
            share: say_share(entry.size, folder.facts.size),
            name: format!("{indent}{}", name_entry(entry)),
            end: say_state(entry).map_or_else(|| say_age(entry.newest, now), Into::into),
        });
        if let Some(inside) = inside {
            list_rows(inside, level + 1, now, rows);
        }
    }
    let sizes = rest.iter().map(|(_, found)| found.entry.size);
    if let Some(size) = sizes.reduce(|sum, size| sum + size) {
        rows.push(Row {
            size,
            share: say_share(size, folder.facts.size),
            name: format!("{indent}{} more, all of them with --json", rest.len()),
            end: String::new(),
        });
    }
}

fn is_a_gap(entry: &FolderEntry) -> bool {
    matches!(
        entry.kind,
        EntryKind::Folder(FolderState::MountPoint { .. } | FolderState::Unreadable)
    )
}

fn describe_file(file: &BigFile, folder: &AnalysedFolder, now: SystemTime) -> Row {
    let size = Size::Exact(file.size);
    let inside = file.path.strip_prefix(&folder.path).unwrap_or(&file.path);
    Row {
        size,
        share: say_share(size, folder.facts.size),
        name: clean_text(inside.as_os_str()),
        end: say_age(Some(file.shown.modified), now),
    }
}

fn write_rows(rows: &[Row], painter: Painter) -> String {
    let width_of_a_size = find_width(rows.iter().map(|row| painter.write_size(row.size)));
    let width_of_a_name = find_width(rows.iter().map(|row| row.name.clone()));
    let write = |row: &Row| {
        let size = format!("{:>width_of_a_size$}", painter.write_size(row.size));
        let size = painter.paint(Colour::Yellow, &size);
        let (share, name, end) = (&row.share, &row.name, &row.end);
        let line = format!("  {size}  {share:>WIDTH_OF_A_SHARE$}  {name:<width_of_a_name$}  {end}");
        format!("{}\n", line.trim_end())
    };
    rows.iter().map(write).collect()
}

pub fn name_entry(entry: &FolderEntry) -> String {
    let name = clean_text(&entry.name);
    if entry.kind.is_folder() {
        format!("{name}{}", std::path::MAIN_SEPARATOR)
    } else {
        name
    }
}

pub fn say_state(entry: &FolderEntry) -> Option<&'static str> {
    match entry.kind {
        EntryKind::Folder(FolderState::MountPoint { is_remote: false }) => Some("another disk"),
        EntryKind::Folder(FolderState::MountPoint { is_remote: true }) => Some("network folder"),
        EntryKind::Folder(FolderState::Unreadable) => Some("cannot be read"),
        EntryKind::FolderNotWalked => Some("not read yet"),
        EntryKind::Folder(_) | EntryKind::File => None,
        EntryKind::Link => Some("link"),
        EntryKind::Special => Some("special file"),
    }
}
