use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;

use super::keys::Action;
use super::{App, Focus, OverlayKind};
use crate::tui::list::Phase;
use crate::tui::message::{Effect, Screen};
use crate::tui::{text, view};

impl App {
    pub(super) fn open_screen(&mut self, screen: Screen) -> Vec<Effect> {
        self.screen = screen;
        self.pointed = screen;
        self.focus = Focus::Panel;
        match screen.find_tool() {
            Some(tool) if self.is_new(tool) => self.start_scan_of(tool),
            Some(_) => Vec::new(),
            None if screen == Screen::History => self.read_history(),
            None => self.look_at_every_tool(),
        }
    }

    pub(super) fn go_home(&mut self) -> Vec<Effect> {
        if self.start == Screen::Overview {
            return self.open_screen(Screen::Overview);
        }
        Vec::new()
    }

    pub(super) fn is_new(&self, tool: Tool) -> bool {
        self.list_of(tool).phase == Phase::NotStarted
    }

    pub(super) fn start_scan(&mut self) -> Vec<Effect> {
        let tool = self.screen.find_tool();
        tool.map_or(Vec::new(), |tool| self.start_scan_of(tool))
    }

    pub(super) fn start_scan_of(&mut self, tool: Tool) -> Vec<Effect> {
        let now = self.now;
        let list = self.list_of_mut(tool);
        if list.is_scanning() {
            return Vec::new();
        }
        list.start_scan(now);
        vec![Effect::StartScan(tool)]
    }

    pub(super) fn act_on_list(&mut self, action: Action) -> Vec<Effect> {
        if self.is_typing() {
            self.edit_filter(action);
            return Vec::new();
        }
        match action {
            Action::Open(screen) => return self.open_screen(screen),
            Action::SwitchFocus => self.switch_focus(),
            _ if self.focus == Focus::Sidebar => return self.act_on_sidebar(action),
            _ if self.screen == Screen::Overview => return self.act_on_overview(action),
            _ if self.screen == Screen::History => return self.act_on_history(action),
            Action::Left => self.switch_focus(),
            Action::ScanAgain => return self.start_scan(),
            Action::Back if !self.has_filter() => return self.go_home(),
            Action::Back => self.clear_filter(),
            Action::GroupByProject => self.group_by_project(),
            Action::Messages => self.open_overlay(OverlayKind::Messages),
            Action::Right => {
                if self
                    .find_list()
                    .is_some_and(|list| list.find_item_at_cursor().is_some())
                {
                    self.open_overlay(OverlayKind::Details);
                }
            }
            Action::Filter => {
                if let Some(list) = self.find_list_mut() {
                    list.view.is_typing_filter = true;
                }
            }
            Action::Sort => self.sort(),
            Action::Tick | Action::TickAll | Action::TickNone | Action::Keep | Action::Enter => {
                return self.act_on_ready_list(action);
            }
            _ => self.move_cursor(action),
        }
        Vec::new()
    }

    fn act_on_ready_list(&mut self, action: Action) -> Vec<Effect> {
        let Some(list) = self.find_list() else {
            return Vec::new();
        };
        if list.is_scanning() {
            self.tell(text::WAIT_FOR_THE_SCAN.into());
            return Vec::new();
        }
        if !list.is_ready() {
            return Vec::new();
        }
        match action {
            Action::Tick => self.toggle_at_cursor(),
            Action::TickAll => {
                let ticked = self.find_list_mut().map(|list| list.tick_what_is_shown());
                self.tell(ticked.map_or(String::new(), text::say_ticked_many));
            }
            Action::TickNone => {
                let count = self.find_list_mut().map(|list| list.untick_what_is_shown());
                self.tell(text::say_unticked_many(count.unwrap_or_default()));
            }
            Action::Keep => return self.keep_at_cursor(),
            _ => self.open_review(),
        }
        Vec::new()
    }

    pub(super) fn toggle_at_cursor(&mut self) {
        let Some(list) = self.find_list_mut() else {
            return;
        };
        let Some((position, _)) = list.find_item_at_cursor() else {
            return;
        };
        match list.toggle(position) {
            Ok(changed) if changed.len() > 1 => {
                self.tell(text::say_unticked_along(changed.len() - 1));
            }
            Ok(_) => {}
            Err(refusal) => {
                let refusal = self.shorten_home(&refusal.to_string());
                self.warn(refusal);
            }
        }
    }

    fn keep_at_cursor(&mut self) -> Vec<Effect> {
        let Some(list) = self.find_list_mut() else {
            return Vec::new();
        };
        let Some((position, _)) = list.find_item_at_cursor() else {
            return Vec::new();
        };
        let Some((path, others)) = list.keep(position) else {
            self.warn(text::NO_KEEP_LIST_FOR_OBJECTS.into());
            return Vec::new();
        };
        let keeping = text::say_keeping(&clean_text(path.as_os_str()));
        self.tell(text::add_what_is_unticked_along(keeping, others));
        self.keeping.push((path.clone(), others));
        vec![Effect::Keep(path)]
    }

    pub(super) fn switch_focus(&mut self) {
        self.pointed = self.screen;
        self.focus = match self.focus {
            Focus::Panel => Focus::Sidebar,
            Focus::Sidebar => Focus::Panel,
        };
    }

    fn act_on_sidebar(&mut self, action: Action) -> Vec<Effect> {
        let place = Screen::ALL
            .iter()
            .position(|screen| *screen == self.pointed);
        let place = place.unwrap_or_default();
        match action {
            Action::Enter | Action::Right => return self.open_screen(self.pointed),
            Action::Back => self.switch_focus(),
            _ => {
                if let Some(distance) = action.find_distance(Screen::ALL.len()) {
                    let wanted = place.saturating_add_signed(distance);
                    let wanted = wanted.min(Screen::ALL.len() - 1);
                    self.pointed = Screen::ALL.get(wanted).copied().unwrap_or(self.pointed);
                }
            }
        }
        Vec::new()
    }

    pub(super) fn move_cursor(&mut self, action: Action) {
        let page = view::count_lines_of_a_page(self);
        if let Some((distance, list)) = action.find_distance(page).zip(self.find_list_mut()) {
            list.view.move_by(distance);
        }
    }

    fn has_filter(&self) -> bool {
        self.find_list()
            .is_some_and(|list| !list.view.filter.is_empty())
    }

    fn clear_filter(&mut self) {
        if let Some(list) = self
            .find_list_mut()
            .filter(|list| !list.view.filter.is_empty())
        {
            list.view.filter.clear();
            list.view.change_order(&list.findings.plan);
        }
    }

    fn edit_filter(&mut self, action: Action) {
        match action {
            Action::Back => self.clear_filter(),
            Action::Enter => {}
            Action::Type(letter) => return self.paste(&letter.to_string()),
            Action::Erase => {
                if let Some(list) = self.find_list_mut() {
                    list.view.filter.pop();
                    list.view.change_order(&list.findings.plan);
                }
                return;
            }
            _ => return self.move_cursor(action),
        }
        if let Some(list) = self.find_list_mut() {
            list.view.is_typing_filter = false;
        }
    }

    pub(super) fn paste(&mut self, text: &str) {
        if !self.is_typing() || self.is_too_small() {
            return;
        }
        if let Some(list) = self.find_list_mut() {
            let typed = text.chars().filter(|letter| !letter.is_control());
            list.view.filter.extend(typed);
            list.view.change_order(&list.findings.plan);
        }
    }
}
