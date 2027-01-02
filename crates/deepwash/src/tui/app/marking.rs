use deepwash_core::providers::analyze::Marked;
use deepwash_core::sanitize::clean_text;

use super::keys::Action;
use super::{App, Focus, Notice};
use crate::commands::Allowed;
use crate::run::PROTECTED_FOLDERS_AWAITED;
use crate::tui::explorer::{Walk, name_folder};
use crate::tui::message::Effect;
use crate::tui::{text, view};

const WHAT_IS_AWAITED: [&str; 2] = [text::WAIT_FOR_THE_CHECK, PROTECTED_FOLDERS_AWAITED];

impl App {
    pub(super) fn note_drawn_rows(&mut self) {
        let sight = view::find_sight_of_the_entries(self);
        let rows = view::find_rows_in_sight(self);
        self.explorer.note_drawing(sight, rows);
    }

    pub(super) fn toggle_mark_at_cursor(&mut self) -> Vec<Effect> {
        if let Some(sentence) = self.explain_why_it_cannot_be_toggled() {
            self.tell(sentence);
            return Vec::new();
        }
        let task = self.explorer.toggle_mark();
        task.map(Effect::Explore).into_iter().collect()
    }

    fn explain_why_it_cannot_be_toggled(&self) -> Option<String> {
        let explorer = &self.explorer;
        if let Some(reason) = &explorer.why_nothing_may_go {
            return Some(text::say_nothing_may_go(reason));
        }
        if explorer.walk != Walk::Ended {
            return Some(text::WAIT_FOR_EVERY_FOLDER.into());
        }
        let (path, entry) = explorer.find_at_cursor()?;
        if !explorer.was_cursor_drawn() {
            return Some(text::ROW_HAS_CHANGED.into());
        }
        if explorer.marks.holds(&path, entry) {
            return None;
        }
        if Marked::describe(&path, entry).is_err() {
            return text::explain_entry(&path, entry, false);
        }
        let around = explorer.marks.find_around(&path)?;
        let around = self.shorten_home(&clean_text(around.as_os_str()));
        Some(text::say_inside_a_mark(&around))
    }

    pub(super) fn take_answer_about(&mut self, mark: &Marked, answer: Result<Allowed, String>) {
        let root = self.explorer.root.clone();
        let refusal = answer.clone().err();
        if self.explorer.marks.settle(&root, mark, answer)
            && let Some(refusal) = refusal
        {
            let name = name_folder(&mark.path);
            self.tell_in_the_explorer(text::say_not_selected(&name, &refusal), true);
        }
        if !self.explorer.marks.is_waiting() {
            self.forget_what_was_awaited();
        }
    }

    fn forget_what_was_awaited(&mut self) {
        let is_about_waiting =
            |notice: &mut Notice| WHAT_IS_AWAITED.contains(&notice.text.as_str());
        self.notice.take_if(is_about_waiting);
        self.notice_for_the_explorer.take_if(is_about_waiting);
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
