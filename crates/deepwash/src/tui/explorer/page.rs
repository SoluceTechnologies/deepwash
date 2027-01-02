use std::ffi::OsString;

use deepwash_core::scan::FolderEntry;

use super::Listing;
use crate::tui::rows_in_sight::{find_first_row, move_cursor};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Biggest,
    Name,
    Oldest,
}

impl Order {
    fn choose_next(self) -> Self {
        match self {
            Self::Biggest => Self::Name,
            Self::Name => Self::Oldest,
            Self::Oldest => Self::Biggest,
        }
    }
}

#[derive(Debug, Default)]
pub struct Page {
    pub listing: Listing,
    pub rows: Vec<usize>,
    pub cursor: usize,
    pub first_row: usize,
    pub order: Order,
    pub filter: String,
    pub is_typing_filter: bool,
    has_moved: bool,
}

impl Page {
    pub fn open(listing: Listing, pointed: Option<OsString>, order: Order) -> Self {
        let mut page = Self {
            listing,
            order,
            ..Self::default()
        };
        page.arrange();
        page.point_at_name(pointed);
        page
    }

    pub fn refresh(&mut self, listing: Listing) {
        let earlier_row = self.cursor;
        let entry = self.find_entry_at_cursor();
        let pointed = entry.filter(|_| self.has_moved);
        let pointed = pointed.map(|entry| entry.name.clone());
        let was_pinned = pointed.is_some();
        self.listing = listing;
        self.arrange();
        self.point_at_name(pointed);
        if was_pinned && !self.has_moved {
            self.point_at(earlier_row.min(self.rows.len().saturating_sub(1)));
        }
    }

    pub fn pin_cursor(&mut self) {
        self.has_moved = true;
    }

    pub fn point_at_name(&mut self, name: Option<OsString>) {
        let position = name.and_then(|name| self.listing.find(&name));
        self.point_at_position(position);
    }

    pub fn find_entry_at_cursor(&self) -> Option<&FolderEntry> {
        self.find_entry_at(self.cursor)
    }

    pub fn find_entry_at(&self, row: usize) -> Option<&FolderEntry> {
        self.listing.entries.get(*self.rows.get(row)?)
    }

    pub fn sort_next(&mut self) {
        self.order = self.order.choose_next();
        self.show_again();
    }

    pub fn change_filter(&mut self, change: impl FnOnce(&mut String)) {
        change(&mut self.filter);
        self.show_again();
    }

    pub fn is_hidden(&self, position: usize) -> bool {
        !self.listing.is_matched(position, &self.read_filter())
    }

    pub fn move_by(&mut self, distance: isize) {
        self.cursor = move_cursor(self.cursor, distance, self.rows.len());
        self.has_moved = true;
    }

    pub fn point_at(&mut self, row: usize) -> bool {
        let is_there = row < self.rows.len();
        if is_there {
            self.cursor = row;
            self.has_moved = true;
        }
        is_there
    }

    pub fn keep_cursor_in_sight(&mut self, height: usize) {
        self.first_row = find_first_row(self.first_row, self.cursor, self.rows.len(), height);
    }

    fn read_filter(&self) -> String {
        self.filter.to_lowercase()
    }

    fn show_again(&mut self) {
        let position = self.rows.get(self.cursor).copied();
        let position = position.filter(|_| self.has_moved);
        self.arrange();
        self.point_at_position(position);
    }

    fn arrange(&mut self) {
        let wanted = self.read_filter();
        let ordered = self.listing.list_in(self.order).iter().copied();
        let matched = ordered.filter(|position| self.listing.is_matched(*position, &wanted));
        self.rows = matched.collect();
    }

    fn point_at_position(&mut self, position: Option<usize>) {
        let mut rows = self.rows.iter();
        let row = position.and_then(|wanted| rows.position(|position| *position == wanted));
        self.has_moved = row.is_some();
        self.cursor = row.unwrap_or(0);
    }
}
