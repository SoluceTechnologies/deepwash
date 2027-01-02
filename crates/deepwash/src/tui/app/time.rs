use std::time::{Duration, SystemTime};

use deepwash_core::model::Tool;

use super::App;
use crate::tui::message::Screen;
use crate::tui::text;

const TIME_BETWEEN_FRAMES_OF_THE_SPINNER: Duration = Duration::from_millis(120);

impl App {
    pub fn tell_time(&self) -> SystemTime {
        self.opened + self.now
    }

    pub fn choose_frame_of_spinner(&self) -> &'static str {
        let frames = self.theme.symbols.spinner;
        let passed = self.now.as_millis() / TIME_BETWEEN_FRAMES_OF_THE_SPINNER.as_millis();
        let index = usize::try_from(passed).unwrap_or_default() % frames.len();
        let first = frames.first().copied().unwrap_or_default();
        if self.theme.is_animated {
            frames.get(index).copied().unwrap_or(first)
        } else {
            text::WORKING
        }
    }

    pub(super) fn advance_time(&mut self, now: Duration) {
        let step = if self.theme.is_animated {
            TIME_BETWEEN_FRAMES_OF_THE_SPINNER
        } else {
            Duration::from_secs(1)
        };
        let count_steps = |time: Duration| time.as_millis() / step.as_millis();
        let has_passed_a_step = count_steps(now) != count_steps(self.now);
        let has_stood_still = self.pace.notice_a_stop(self.now, now);
        let earlier = self.now;
        self.now = self.now.max(now);
        let is_working = self.is_removing()
            || Tool::IN_THE_OVERVIEW
                .iter()
                .any(|tool| self.list_of(*tool).is_scanning())
            || self.history.is_reading
            || self.explorer.is_working()
            || (self.screen == Screen::Status && self.dashboard.latest.is_none());
        let has_passed_a_second = now.as_secs() != earlier.as_secs();
        let shows_an_age = self.screen == Screen::Status && self.dashboard.find_age(now).is_some();
        self.needs_drawing |= has_stood_still
            || (is_working && has_passed_a_step)
            || (shows_an_age && has_passed_a_second);
    }
}
