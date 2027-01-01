use super::App;
use super::keys::Action;
use crate::tui::message::{Screen, Stage};

impl App {
    pub(super) fn is_typing(&self) -> bool {
        let is_open = if self.screen == Screen::Analyze {
            self.explorer.has_a_folder() && self.explorer.page().is_typing_filter
        } else {
            self.find_list()
                .is_some_and(|list| list.view.is_typing_filter)
        };
        is_open && self.stage == Stage::List && self.overlay.is_none()
    }

    pub(super) fn type_filter(&mut self, is_typing: bool) {
        if self.screen == Screen::Analyze {
            self.explorer.page_mut().is_typing_filter = is_typing;
        } else if let Some(list) = self.find_list_mut() {
            list.view.is_typing_filter = is_typing;
        }
    }

    pub(super) fn has_filter(&self) -> bool {
        if self.screen == Screen::Analyze {
            return self.explorer.has_a_folder() && !self.explorer.page().filter.is_empty();
        }
        self.find_list()
            .is_some_and(|list| !list.view.filter.is_empty())
    }

    pub(super) fn clear_filter(&mut self) {
        if self.has_filter() {
            self.change_filter(String::clear);
        }
    }

    pub(super) fn edit_filter(&mut self, action: Action) {
        match action {
            Action::Back => self.clear_filter(),
            Action::Enter => {}
            Action::Type(letter) => return self.paste(&letter.to_string()),
            Action::Erase => {
                return self.change_filter(|filter| {
                    filter.pop();
                });
            }
            _ => return self.move_cursor(action),
        }
        self.type_filter(false);
    }

    pub(super) fn paste(&mut self, text: &str) {
        if !self.is_typing() || self.is_too_small() {
            return;
        }
        let typed = text.chars().filter(|letter| !letter.is_control());
        self.change_filter(|filter| filter.extend(typed));
    }

    fn change_filter(&mut self, change: impl FnOnce(&mut String)) {
        if self.screen == Screen::Analyze {
            self.explorer.page_mut().change_filter(change);
        } else if let Some(list) = self.find_list_mut() {
            change(&mut list.view.filter);
            list.view.change_order(&list.findings.plan);
        }
    }
}
