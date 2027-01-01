use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::EntryKind;

use super::keys::Action;
use super::{App, Focus};
use crate::tui::message::Effect;
use crate::tui::{text, view};

impl App {
    pub(super) fn note_drawn_rows(&mut self) {
        let rows = view::find_rows_in_sight(self);
        self.explorer.note_drawing(rows);
    }

    pub(super) fn toggle_mark_at_cursor(&mut self) {
        let Some((path, entry)) = self.explorer.find_at_cursor() else {
            return;
        };
        if !self.explorer.was_cursor_drawn() {
            return self.tell(text::ROW_HAS_CHANGED.into());
        }
        if entry.shown.is_none() || entry.kind == EntryKind::FolderNotWalked {
            let reason = text::explain_state(entry).unwrap_or(text::NOT_LOOKED_AT);
            return self.warn(reason.into());
        }
        let around = self.explorer.marks.find_around(&path);
        let around = around.filter(|_| !self.explorer.marks.holds(&path, entry));
        if let Some(around) = around {
            let around = self.shorten_home(&clean_text(around.as_os_str()));
            return self.tell(text::say_inside_a_mark(&around));
        }
        self.explorer.toggle_mark();
    }

    pub(super) fn click_in_the_explorer(&mut self, row: usize, is_on_the_box: bool) -> Vec<Effect> {
        self.focus = Focus::Panel;
        self.notice = None;
        if self.explorer.is_opening() || !self.explorer.page_mut().point_at(row) {
            return Vec::new();
        }
        if is_on_the_box {
            return self.act_on_explorer(Action::Tick);
        }
        let entry = self.explorer.find_at_cursor();
        if entry.is_some_and(|(_, entry)| entry.kind.is_folder()) {
            return self.open_entry_at_cursor();
        }
        Vec::new()
    }
}
