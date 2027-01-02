use std::ffi::OsString;
use std::path::PathBuf;

use super::{Explorer, ExplorerTask, Listing, Order, Page, Place};

pub enum Arrival {
    Arrived,
    WentElsewhere(PathBuf),
    TooLate,
}

impl Explorer {
    pub fn is_leaving(&self) -> bool {
        let is_elsewhere =
            |folder: &PathBuf| self.place != Place::Folder || *folder != self.folder.listing.folder;
        self.opening.as_ref().is_some_and(is_elsewhere)
    }

    pub fn type_ahead(&mut self) {
        self.has_typed_ahead = true;
        let page = self.page_mut();
        page.change_filter(String::clear);
        page.is_typing_filter = true;
    }

    pub fn sort_ahead(&mut self) -> Order {
        self.folder.sort_next();
        self.folder.order
    }

    fn take_what_was_typed_ahead(&mut self) -> Option<(String, bool)> {
        std::mem::take(&mut self.has_typed_ahead).then(|| {
            let page = self.page_mut();
            let typed = (page.filter.clone(), page.is_typing_filter);
            page.change_filter(String::clear);
            page.is_typing_filter = false;
            typed
        })
    }

    pub fn open(&mut self, folder: PathBuf, came_from: Option<OsString>) -> ExplorerTask {
        self.has_typed_ahead = false;
        self.page_mut().is_typing_filter = false;
        self.ask_for(folder, came_from)
    }

    fn ask_for(&mut self, folder: PathBuf, came_from: Option<OsString>) -> ExplorerTask {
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
        self.ask_for(folder, came_from)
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
        let typed_ahead = self.take_what_was_typed_ahead();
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
        if let Some((filter, is_typing)) = typed_ahead {
            let page = self.page_mut();
            page.change_filter(|earlier| *earlier = filter);
            page.is_typing_filter = is_typing;
        }
        gone.map_or(Arrival::Arrived, Arrival::WentElsewhere)
    }
}
