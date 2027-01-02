use std::time::Duration;

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::keys::Action;
use super::{App, Focus};
use crate::tui::message::{Effect, Screen, Stage};
use crate::tui::view;

const ROWS_OF_THE_WHEEL: usize = 3;
const TIME_OF_A_DOUBLE_CLICK: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy)]
pub struct Click {
    column: u16,
    line: u16,
    at: Duration,
}

impl Click {
    fn repeats(&self, earlier: &Self) -> bool {
        (self.column, self.line) == (earlier.column, earlier.line)
            && self.at.saturating_sub(earlier.at) < TIME_OF_A_DOUBLE_CLICK
    }
}

impl App {
    pub(super) fn react_to_mouse(&mut self, mouse: MouseEvent) -> Vec<Effect> {
        if self.is_too_small() {
            return Vec::new();
        }
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll(Action::Up),
            MouseEventKind::ScrollDown => self.scroll(Action::Down),
            MouseEventKind::Down(MouseButton::Left) => {
                return self.click(mouse.column, mouse.row);
            }
            _ => {}
        }
        Vec::new()
    }

    fn scroll(&mut self, action: Action) {
        self.notice = None;
        for _ in 0..ROWS_OF_THE_WHEEL {
            match self.stage {
                _ if self.overlay.is_some() => self.act_on_overlay(action),
                Stage::List if self.screen == Screen::History => self.scroll_history(action),
                Stage::List => self.move_cursor(action),
                _ => self.scroll_removal(action),
            }
        }
    }

    fn click(&mut self, column: u16, line: u16) -> Vec<Effect> {
        let click = Click {
            column,
            line,
            at: self.now,
        };
        let earlier = self.last_click.replace(click);
        let is_repeated = earlier.is_some_and(|earlier| click.repeats(&earlier));
        if is_repeated || self.stage != Stage::List || self.overlay.is_some() {
            return Vec::new();
        }
        if let Some(screen) = view::find_screen_at(self, column, line) {
            return self.open_screen(screen);
        }
        if let Some(tool) = view::find_tool_at(self, column, line) {
            self.overview.pointed = tool;
            return self.open_pointed_tool();
        }
        if let Some(run) = view::find_run_at(self, column, line) {
            self.focus = Focus::Panel;
            self.history.cursor = run;
            self.history.open_run_at_cursor();
            return Vec::new();
        }
        if let Some((row, is_on_the_box)) = view::find_entry_at(self, column, line) {
            return self.click_in_the_explorer(row, is_on_the_box);
        }
        let Some(row) = view::find_row_at(self, column, line) else {
            return Vec::new();
        };
        self.focus = Focus::Panel;
        self.notice = None;
        let list = self.find_list_mut();
        if list.is_some_and(|list| list.view.point_at(row) && list.is_ready()) {
            self.toggle_at_cursor();
        }
        Vec::new()
    }
}
