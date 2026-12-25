use std::time::Duration;

use ratatui::crossterm::event::KeyEvent;

use super::keys::{Action, read_key};
use super::{App, Notice, OverlayKind};
use crate::tui::message::{Effect, Stage};
use crate::tui::{text, view};

impl App {
    pub(super) fn is_typing(&self) -> bool {
        let list = self.find_list();
        self.stage == Stage::List
            && self.overlay.is_none()
            && list.is_some_and(|list| list.view.is_typing_filter)
    }

    pub(super) fn react_to_key(&mut self, key: KeyEvent, read_at: Duration) -> Vec<Effect> {
        let Some(action) = read_key(key, self.is_typing()) else {
            return Vec::new();
        };
        let may_be_left_out = action != Action::Interrupt && !self.is_removing();
        if may_be_left_out && self.pace.is_deaf(self.now) {
            let has_problem = self.notice.as_ref().is_some_and(|notice| notice.is_problem);
            if !has_problem {
                self.tell(text::KEY_LEFT_OUT.into());
            }
            return Vec::new();
        }
        self.pace.note_press(read_at);
        self.act(action)
    }

    pub(super) fn act(&mut self, action: Action) -> Vec<Effect> {
        if self.is_removing() {
            return self.act_during_removal(action);
        }
        match action {
            Action::Interrupt => {
                self.tally.note_interruption();
                return vec![Effect::Quit];
            }
            Action::Quit => return vec![Effect::Quit],
            _ if self.is_too_small() => return Vec::new(),
            _ => {}
        }
        let is_out_of_sight = !view::is_cursor_in_sight(self);
        self.notice = None;
        if self.overlay.is_some() {
            self.act_on_overlay(action);
            return Vec::new();
        }
        if self.stage == Stage::List && is_out_of_sight && action.needs_the_row_at_the_cursor() {
            return Vec::new();
        }
        match (self.stage, action) {
            (_, Action::Help) => self.open_overlay(OverlayKind::Help),
            (Stage::List, _) => return self.act_on_list(action),
            (Stage::Review, _) => self.act_on_review(action),
            (Stage::Confirm, _) => return self.act_on_confirm(action),
            (Stage::Progress, _) => {}
            (Stage::Result, _) => return self.act_on_result(action),
        }
        Vec::new()
    }

    pub(super) fn tell(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            is_problem: false,
        });
    }

    pub(super) fn warn(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            is_problem: true,
        });
    }
}
