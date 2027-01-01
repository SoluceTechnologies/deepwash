mod listing;
mod marks;
mod news;
mod page;

use std::ffi::OsString;
use std::ops::Range;
use std::path::{Path, PathBuf};

use deepwash_core::model::FileIdentity;
use deepwash_core::scan::FolderEntry;

pub use listing::Listing;
use marks::Marks;
pub use marks::{describe_mark, is_unchanged};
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

#[derive(Debug, PartialEq, Eq)]
struct Drawn {
    row: usize,
    path: PathBuf,
    identity: Option<FileIdentity>,
}

#[derive(Debug, Default)]
pub struct Explorer {
    pub walk: Walk,
    pub root: PathBuf,
    pub place: Place,
    pub marks: Marks,
    pub can_reveal: bool,
    pub knows_the_largest: bool,
    folder: Page,
    largest: Page,
    oldest: Page,
    opening: Option<PathBuf>,
    came_from: Option<OsString>,
    request: u64,
    walk_number: u64,
    drawn: Vec<Drawn>,
}

pub enum Arrival {
    Arrived,
    WentElsewhere(PathBuf),
    TooLate,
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

    pub fn is_about(&self, walk: u64) -> bool {
        self.walk_number == walk
    }

    pub fn has_a_folder(&self) -> bool {
        !self.folder.listing.folder.as_os_str().is_empty()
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
        let entry = page.find_entry_at_cursor()?;
        Some((page.listing.locate(entry), entry))
    }

    pub fn start_walk(&mut self) -> ExplorerTask {
        self.walk = Walk::Walking;
        self.walk_number += 1;
        ExplorerTask::Walk {
            walk: self.walk_number,
            marked: self.marks.list(),
        }
    }

    pub fn note_drawing(&mut self, rows: Range<usize>) {
        let drawn = rows.filter_map(|row| self.describe_row(row));
        self.drawn = drawn.collect();
    }

    pub fn was_cursor_drawn(&self) -> bool {
        let now = self.describe_row(self.page().cursor);
        now.is_some_and(|row| self.drawn.contains(&row))
    }

    fn describe_row(&self, row: usize) -> Option<Drawn> {
        let page = self.page();
        let entry = page.find_entry_at(row)?;
        Some(Drawn {
            row,
            path: page.listing.locate(entry),
            identity: entry.shown.as_ref().map(|shown| shown.identity),
        })
    }

    pub fn open(&mut self, folder: PathBuf, came_from: Option<OsString>) -> ExplorerTask {
        self.request += 1;
        self.came_from = came_from;
        self.opening = Some(folder.clone());
        ExplorerTask::Open {
            request: self.request,
            folder,
        }
    }

    pub fn open_again(&mut self) -> ExplorerTask {
        let came_from = self.came_from.take();
        let folder = self.opening.take();
        let folder = folder.unwrap_or_else(|| self.folder.listing.folder.clone());
        self.open(folder, came_from)
    }

    pub fn leave_folder(&mut self) -> Option<ExplorerTask> {
        let folder = self.opening.as_ref();
        let folder = folder.unwrap_or(&self.folder.listing.folder).clone();
        if folder == self.root || !self.has_a_folder() {
            return None;
        }
        let parent = folder.parent()?.to_path_buf();
        let name = folder.file_name().map(Into::into);
        Some(self.open(parent, name))
    }

    pub fn arrive(&mut self, request: u64, listing: Listing) -> Arrival {
        if request != self.request {
            return Arrival::TooLate;
        }
        let wanted = self.opening.take();
        let came_from = self.came_from.take();
        let gone = wanted.filter(|wanted| *wanted != listing.folder);
        if listing.folder == self.folder.listing.folder {
            self.folder.refresh(listing);
            if came_from.is_some() {
                self.folder.point_at_name(came_from);
                self.place = Place::Folder;
            }
        } else {
            self.folder = Page::open(listing, came_from, self.folder.order);
            self.place = if gone.is_some() {
                self.place
            } else {
                Place::Folder
            };
        }
        gone.map_or(Arrival::Arrived, Arrival::WentElsewhere)
    }

    pub fn finish_walk(&mut self, walked: Walked) -> Vec<String> {
        self.walk = Walk::Ended;
        self.knows_the_largest = true;
        self.largest.refresh(walked.largest);
        self.oldest.refresh(walked.oldest);
        self.marks.replace(&self.root, walked.marked)
    }

    pub fn toggle_mark(&mut self) {
        if let Some((path, entry)) = self.find_at_cursor() {
            let entry = entry.clone();
            self.marks.toggle(&self.root, path, &entry);
            self.page_mut().pin_cursor();
        }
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
