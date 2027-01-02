use deepwash_core::model::Tool;
use deepwash_core::providers::is_upkeep_report;
use deepwash_core::sanitize::clean_text;

use super::keys::Action;
use super::{App, Focus, OverlayKind};
use crate::out::way_out::WayOut;
use crate::tui::list::Phase;
use crate::tui::message::{Effect, Screen};
use crate::tui::{text, view};

impl App {
    pub(super) fn open_screen(&mut self, screen: Screen) -> Vec<Effect> {
        let was_watching = self.screen == Screen::Status;
        if was_watching && screen == Screen::Status {
            self.focus = Focus::Panel;
            return Vec::new();
        }
        let mut effects = self.show_screen(screen);
        effects.extend(was_watching.then_some(Effect::StopWatching));
        effects
    }

    pub(super) fn show_screen(&mut self, screen: Screen) -> Vec<Effect> {
        self.screen = screen;
        self.pointed = screen;
        self.focus = Focus::Panel;
        match screen.find_tool() {
            Some(tool) if self.is_new(tool) => self.start_scan_of(tool),
            Some(_) => Vec::new(),
            None => match screen {
                Screen::History => self.read_history(),
                Screen::Analyze => {
                    self.notice = self.notice_for_the_explorer.take().or(self.notice.take());
                    self.start_exploring()
                }
                Screen::Status => vec![Effect::StartWatching],
                Screen::Overview
                | Screen::Clean
                | Screen::Docker
                | Screen::Purge
                | Screen::Installer
                | Screen::Uninstall
                | Screen::Optimize => self.look_at_every_tool(),
            },
        }
    }

    pub fn can_go_home(&self) -> bool {
        self.start == Screen::Overview
    }

    pub(super) fn go_home(&mut self) -> Vec<Effect> {
        if self.can_go_home() {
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
            _ if self.screen == Screen::Analyze => return self.act_on_explorer(action),
            _ if self.screen == Screen::Status => return self.act_on_dashboard(action),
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
            Action::Filter => self.type_filter(true),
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
            let way_out = WayOut::of(list.tool);
            self.tell(way_out.say_to_wait_for_the_scan().into());
            return Vec::new();
        }
        if !list.is_ready() {
            return Vec::new();
        }
        match action {
            Action::Tick => self.toggle_at_cursor(),
            Action::TickAll if list.tool == Tool::Uninstall => {
                self.tell(text::NO_SELECT_ALL_FOR_APPLICATIONS.into());
            }
            Action::TickAll => {
                let ticked = self.find_list_mut().map(|list| list.tick_what_is_shown());
                let said = ticked.map(|many| text::say_ticked_many(many, self.choose_way_out()));
                self.tell(said.unwrap_or_default());
            }
            Action::TickNone => {
                let count = self.find_list_mut().map(|list| list.untick_what_is_shown());
                let way_out = self.choose_way_out();
                self.tell(text::say_unticked_many(count.unwrap_or_default(), way_out));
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
        let Some((position, item)) = list.find_item_at_cursor() else {
            return;
        };
        let item_is_a_report = is_upkeep_report(item);
        if item_is_a_report {
            return self.tell(text::A_REPORT_HAS_NO_BOX.into());
        }
        match list.toggle(position) {
            Ok(changed) if changed.len() > 1 => {
                let others = changed.len() - 1;
                let is_ticked = list.ticks.holds(position);
                self.tell(if is_ticked {
                    text::say_ticked_along(others)
                } else {
                    text::say_unticked_along(others)
                });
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
        let tool = list.tool;
        let Some((path, others)) = list.keep(position) else {
            self.warn(match tool {
                Tool::Uninstall => text::NO_KEEP_LIST_FOR_APPLICATIONS.into(),
                Tool::Optimize => text::NO_KEEP_LIST_FOR_TASKS.into(),
                Tool::Clean | Tool::Docker | Tool::Purge | Tool::Installer | Tool::Analyze => {
                    text::NO_KEEP_LIST_FOR_OBJECTS.into()
                }
            });
            return Vec::new();
        };
        let keeping = text::say_keeping(&clean_text(path.as_os_str()));
        self.tell(text::add_what_is_unticked_along(keeping, others));
        self.keeping.push((path.clone(), others));
        vec![Effect::Keep(path)]
    }

    fn act_on_dashboard(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Back => return self.go_home(),
            Action::Left => self.switch_focus(),
            Action::Enter | Action::Right if self.dashboard.latest.is_some() => {
                self.open_overlay(OverlayKind::Details);
            }
            _ => self.move_cursor(action),
        }
        Vec::new()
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
        if self.screen == Screen::Analyze {
            return self.move_in_the_explorer(action);
        }
        let page = view::count_lines_of_a_page(self);
        if self.screen == Screen::Status {
            let distance = action.find_distance(page).unwrap_or_default();
            return self.dashboard.scroll(distance);
        }
        if let Some((distance, list)) = action.find_distance(page).zip(self.find_list_mut()) {
            list.view.move_by(distance);
        }
    }
}
