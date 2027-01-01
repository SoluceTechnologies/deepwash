use deepwash_core::providers::analyze::Marked;
use deepwash_core::sanitize::clean_text;

use super::keys::Action;
use super::{App, Focus};
use crate::tui::explorer::Walk;
use crate::tui::message::Effect;
use crate::tui::{text, view};

impl App {
    pub(super) fn note_drawn_rows(&mut self) {
        let sight = view::find_sight_of_the_entries(self);
        let rows = view::find_rows_in_sight(self);
        self.explorer.note_drawing(sight, rows);
    }

    pub(super) fn toggle_mark_at_cursor(&mut self) {
        let Some((path, entry)) = self.explorer.find_at_cursor() else {
            return;
        };
        if self.explorer.walk != Walk::Ended {
            return;
        }
        if !self.explorer.was_cursor_drawn() {
            return self.tell(text::ROW_HAS_CHANGED.into());
        }
        if self.explorer.marks.holds(&path, entry) {
            return self.explorer.toggle_mark();
        }
        if Marked::describe(&path, entry).is_err() {
            let reason = text::explain_entry(&path, entry, false);
            return self.warn(reason.unwrap_or_default());
        }
        if let Some(around) = self.explorer.marks.find_around(&path) {
            let around = self.shorten_home(&clean_text(around.as_os_str()));
            return self.tell(text::say_inside_a_mark(&around));
        }
        self.explorer.toggle_mark();
    }

    pub(super) fn click_in_the_explorer(&mut self, row: usize, is_on_the_box: bool) -> Vec<Effect> {
        self.focus = Focus::Panel;
        self.notice = None;
        if self.explorer.is_opening() || !self.explorer.has_a_folder() {
            return Vec::new();
        }
        let sight = view::find_sight_of_the_entries(self);
        if !self.explorer.was_drawn_at(sight) {
            self.tell(text::ROW_HAS_CHANGED.into());
            return Vec::new();
        }
        if !self.explorer.page_mut().point_at(row) {
            return Vec::new();
        }
        if is_on_the_box {
            return self.act_on_explorer(Action::Tick);
        }
        let has_settled = self.explorer.walk == Walk::Ended;
        if has_settled && !self.explorer.was_cursor_drawn() {
            self.tell(text::ROW_HAS_CHANGED.into());
            return Vec::new();
        }
        let entry = self.explorer.find_at_cursor();
        if entry.is_some_and(|(_, entry)| entry.kind.is_folder()) {
            return self.open_entry_at_cursor();
        }
        Vec::new()
    }
}
