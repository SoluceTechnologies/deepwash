use super::App;
use super::keys::Action;
use crate::tui::message::Effect;
use crate::tui::view;

impl App {
    pub(super) fn read_history(&mut self) -> Vec<Effect> {
        if self.history.is_reading {
            return Vec::new();
        }
        self.history.is_reading = true;
        vec![Effect::ReadHistory]
    }

    pub(super) fn act_on_history(&mut self, action: Action) -> Vec<Effect> {
        let is_opened = self.history.opened.is_some();
        match action {
            Action::ScanAgain => return self.read_history(),
            Action::Back | Action::Left if is_opened => self.history.opened = None,
            Action::Left => self.switch_focus(),
            Action::Back => return self.go_home(),
            Action::Enter | Action::Right if !is_opened => self.history.open_run_at_cursor(),
            _ => self.scroll_history(action),
        }
        Vec::new()
    }

    pub(super) fn scroll_history(&mut self, action: Action) {
        let page = view::count_lines_of_a_page(self);
        let Some(distance) = action.find_distance(page) else {
            return;
        };
        if self.history.opened.is_some() {
            view::scroll_opened_run(self, distance);
        } else {
            self.history.move_cursor(distance);
        }
    }
}
