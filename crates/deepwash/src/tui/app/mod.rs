mod keys;
mod list_stage;
mod mouse;
mod overlay;
mod pace;
mod removal_stages;
mod scans;
mod time;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use deepwash_core::model::Tool;
use ratatui::Frame;

pub use overlay::{Overlay, OverlayKind};
use pace::Pace;

use super::list::ToolList;
use super::message::{Effect, Msg, Screen, Stage};
use super::removal::Removal;
use super::tally::Tally;
use super::theme::Theme;
use super::view;
use crate::exit::Exit;
use keys::{Action, read_key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Panel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub is_problem: bool,
}

#[derive(Debug)]
pub struct App {
    pub theme: Theme,
    pub screen: Screen,
    pub focus: Focus,
    pub pointed: Screen,
    pub stage: Stage,
    pub removal: Option<Removal>,
    pub overlay: Option<Overlay>,
    pub notice: Option<Notice>,
    pub size: (u16, u16),
    pub now: Duration,
    opened: SystemTime,
    start: Screen,
    docker: ToolList,
    purge: ToolList,
    pace: Pace,
    tally: Tally,
    needs_drawing: bool,
    keeping: Vec<(PathBuf, usize)>,
}

impl App {
    pub fn new(start: Screen, theme: Theme, opened: SystemTime) -> Self {
        Self {
            theme,
            screen: start,
            focus: Focus::Panel,
            pointed: start,
            stage: Stage::List,
            removal: None,
            overlay: None,
            notice: None,
            size: (0, 0),
            now: Duration::ZERO,
            opened,
            start,
            docker: ToolList::new(Tool::Docker),
            purge: ToolList::new(Tool::Purge),
            pace: Pace::default(),
            tally: Tally::default(),
            needs_drawing: true,
            keeping: Vec::new(),
        }
    }

    pub fn open(&mut self) -> Vec<Effect> {
        self.open_screen(self.start)
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        if !matches!(msg, Msg::Tick(_)) {
            self.needs_drawing = true;
        }
        let effects = match msg {
            Msg::Tick(now) => {
                self.advance_time(now);
                Vec::new()
            }
            Msg::Key(key) => read_key(key, self.is_typing()).map_or(Vec::new(), |action| {
                self.pace.note_press(self.now);
                self.act(action)
            }),
            Msg::Interrupt => self.act(Action::Interrupt),
            Msg::Mouse(mouse) => self.react_to_mouse(mouse),
            Msg::Paste(text) => {
                self.paste(&text);
                Vec::new()
            }
            Msg::Resize(width, height) => {
                self.size = (width, height);
                Vec::new()
            }
            Msg::Scan(tool, event) => {
                self.list_of_mut(tool).record(event);
                Vec::new()
            }
            Msg::ScanWaits(tool, awaited) => {
                self.list_of_mut(tool).wait_for(awaited);
                Vec::new()
            }
            Msg::ScanDone(tool, result) => {
                self.finish_scan(tool, result);
                Vec::new()
            }
            Msg::Kept(path, result) => {
                self.report_kept(&path, result);
                Vec::new()
            }
            Msg::Apply(event) => {
                self.follow_removal(event);
                Vec::new()
            }
            Msg::Applied(result) => {
                self.finish_removal(result);
                Vec::new()
            }
        };
        view::keep_in_sight(self);
        effects
    }

    pub fn draw(&self, frame: &mut Frame) {
        view::draw(self, frame);
    }

    pub fn take_need_for_drawing(&mut self) -> bool {
        std::mem::take(&mut self.needs_drawing)
    }

    pub fn list_of(&self, tool: Tool) -> &ToolList {
        if tool == Tool::Docker {
            &self.docker
        } else {
            &self.purge
        }
    }

    fn list_of_mut(&mut self, tool: Tool) -> &mut ToolList {
        if tool == Tool::Docker {
            &mut self.docker
        } else {
            &mut self.purge
        }
    }

    pub fn find_list(&self) -> Option<&ToolList> {
        self.screen.find_tool().map(|tool| self.list_of(tool))
    }

    pub fn find_list_mut(&mut self) -> Option<&mut ToolList> {
        self.screen.find_tool().map(|tool| self.list_of_mut(tool))
    }

    pub fn is_too_small(&self) -> bool {
        view::is_too_small(self.size)
    }

    pub fn conclude(&self) -> Exit {
        let scan = self.start.find_tool().map(|tool| &self.list_of(tool).phase);
        self.tally.conclude(scan)
    }

    pub fn list_farewells(&self) -> &[String] {
        &self.tally.farewells
    }

    pub fn has_started_a_removal(&self) -> bool {
        self.is_removing() || !self.tally.farewells.is_empty()
    }

    pub fn is_removing(&self) -> bool {
        self.stage == Stage::Progress
    }

    fn is_typing(&self) -> bool {
        let list = self.find_list();
        self.stage == Stage::List
            && self.overlay.is_none()
            && list.is_some_and(|list| list.view.is_typing_filter)
    }

    fn act(&mut self, action: Action) -> Vec<Effect> {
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
        self.notice = None;
        if self.overlay.is_some() {
            self.act_on_overlay(action);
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

    fn tell(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            is_problem: false,
        });
    }

    fn warn(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            is_problem: true,
        });
    }
}
