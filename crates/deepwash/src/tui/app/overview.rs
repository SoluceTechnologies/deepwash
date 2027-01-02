use deepwash_core::model::Tool;

use super::keys::Action;
use super::{App, OverlayKind};
use crate::tui::message::{Effect, Screen};
use crate::tui::text;

impl App {
    pub(super) fn look_at_every_tool(&mut self) -> Vec<Effect> {
        self.scan_every_tool(|app, tool| app.is_new(tool))
    }

    fn scan_every_tool(&mut self, is_wanted: impl Fn(&Self, Tool) -> bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        for &tool in Tool::IN_THE_OVERVIEW {
            if is_wanted(self, tool) {
                effects.extend(self.start_scan_of(tool));
            }
        }
        effects.push(Effect::ReadDisk);
        effects
    }

    pub(super) fn open_pointed_tool(&mut self) -> Vec<Effect> {
        let screen = Screen::of(self.overview.pointed);
        screen.map_or(Vec::new(), |screen| self.open_screen(screen))
    }

    pub(super) fn act_on_overview(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Enter | Action::Right => {
                return self.open_pointed_tool();
            }
            Action::ScanAgain => return self.scan_every_tool(|_, _| true),
            Action::Left => self.switch_focus(),
            Action::Messages => self.open_overlay(OverlayKind::Messages),
            Action::Tick | Action::TickAll | Action::TickNone | Action::Keep => {
                self.tell(text::OPEN_A_TOOL_TO_TICK.into());
            }
            _ => {
                if let Some(distance) = action.find_distance(Tool::IN_THE_OVERVIEW.len()) {
                    self.overview.point_further(distance);
                }
            }
        }
        Vec::new()
    }
}
