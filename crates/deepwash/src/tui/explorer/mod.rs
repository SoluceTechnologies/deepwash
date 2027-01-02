mod drawing;
mod leaving;
mod listing;
mod marks;
mod news;
mod page;

use std::ffi::OsString;
use std::ops::Range;
use std::path::{Path, PathBuf};

use deepwash_core::scan::FolderEntry;

pub use drawing::Sight;
use drawing::{Drawing, DrawnRow};
pub use leaving::Arrival;
pub use listing::Listing;
pub use marks::Answer;
use marks::Marks;
pub use news::{ExplorerNews, ExplorerTask, Walked};
pub use page::{Order, Page};

use crate::exit::Failure;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Walk {
    #[default]
    NotStarted,
    Walking,
    Ended,
    Failed(Failure),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Folder,
    Largest,
    Oldest,
}

#[derive(Debug, Default)]
pub struct Explorer {
    pub walk: Walk,
    pub root: PathBuf,
    pub place: Place,
    pub marks: Marks,
    pub can_reveal: bool,
    pub why_nothing_may_go: Option<String>,
    pub warning: Option<&'static str>,
    pub knows_the_largest: bool,
    pub is_outdated: bool,
    folder: Page,
    largest: Page,
    oldest: Page,
    opening: Option<PathBuf>,
    came_from: Option<OsString>,
    request: u64,
    walk_number: u64,
    drawing: Drawing,
    has_typed_ahead: bool,
}

impl Explorer {
    pub fn is_walking(&self) -> bool {
        self.walk == Walk::Walking
    }

    pub fn is_working(&self) -> bool {
        self.is_walking() || self.opening.is_some()
    }

    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    #[cfg(test)]
    pub fn find_request(&self) -> u64 {
        self.request
    }

    pub fn is_about(&self, walk: u64) -> bool {
        self.walk_number == walk
    }

    pub fn has_a_folder(&self) -> bool {
        let has_failed = matches!(self.walk, Walk::Failed(_));
        !has_failed && !self.folder.listing.folder.as_os_str().is_empty()
    }

    pub fn is_at_the_root(&self) -> bool {
        self.place == Place::Folder && self.folder.listing.folder == self.root
    }

    pub fn page(&self) -> &Page {
        match self.place {
            Place::Folder => &self.folder,
            Place::Largest => &self.largest,
            Place::Oldest => &self.oldest,
        }
    }

    pub fn page_mut(&mut self) -> &mut Page {
        match self.place {
            Place::Folder => &mut self.folder,
            Place::Largest => &mut self.largest,
            Place::Oldest => &mut self.oldest,
        }
    }

    pub fn find_at_cursor(&self) -> Option<(PathBuf, &FolderEntry)> {
        let page = self.page();
        let entry = page.find_entry_at_cursor();
        let entry = entry.filter(|_| self.has_a_folder())?;
        Some((page.listing.locate(entry), entry))
    }

    pub fn start_walk(&mut self) -> ExplorerTask {
        self.walk = Walk::Walking;
        self.is_outdated = false;
        self.walk_number += 1;
        ExplorerTask::Walk {
            walk: self.walk_number,
            marked: self.marks.list_with_the_awaited(),
        }
    }

    pub fn note_drawing(&mut self, sight: Option<Sight>, rows: Range<usize>) {
        let rows = rows.filter_map(|row| self.describe_row(row)).collect();
        self.drawing = Drawing { sight, rows };
    }

    pub fn was_drawn_at(&self, sight: Option<Sight>) -> bool {
        sight.is_some() && self.drawing.sight == sight
    }

    pub fn was_cursor_drawn(&self) -> bool {
        let now = self.describe_row(self.page().cursor);
        now.is_some_and(|row| self.drawing.rows.contains(&row))
    }

    fn describe_row(&self, row: usize) -> Option<DrawnRow> {
        let page = self.page();
        let entry = page.find_entry_at(row)?;
        Some(DrawnRow {
            row,
            path: page.listing.locate(entry),
            entry: FolderEntry {
                id: None,
                ..entry.clone()
            },
        })
    }

    pub fn finish_walk(&mut self, walked: Walked) -> Vec<String> {
        self.walk = Walk::Ended;
        self.knows_the_largest = true;
        self.root = walked.root;
        self.largest.refresh(walked.largest);
        self.oldest.refresh(walked.oldest);
        self.marks.replace(&self.root, &walked.marked)
    }

    pub fn toggle_mark(&mut self) -> Option<ExplorerTask> {
        let (path, entry) = self.find_at_cursor()?;
        let entry = entry.clone();
        let mark = self.marks.toggle(&self.root, path, &entry);
        self.page_mut().pin_cursor();
        mark.map(|mark| ExplorerTask::AskTheGate {
            root: self.root.clone(),
            mark: Box::new(mark),
        })
    }

    pub fn refresh_marks(&mut self) -> Vec<String> {
        self.marks.refresh(&self.root, &self.folder.listing)
    }

    pub fn find_mark_around_the_folder(&self) -> Option<&Path> {
        let folder = &self.folder.listing.folder;
        let mut from_here_up = folder.ancestors();
        from_here_up.find(|folder| self.marks.is_marked(folder))
    }

    pub fn count_marks_out_of_sight(&self) -> usize {
        let page = self.page();
        let marked = self.marks.iterate_paths();
        let marked = marked.filter_map(|path| page.listing.find_path(path));
        marked.filter(|position| page.is_hidden(*position)).count()
    }
}

pub fn name_folder(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    deepwash_core::sanitize::clean_text(name)
}
