mod acting;
mod exploring;
mod filter;
mod history;
mod keys;
mod list_stage;
mod marking;
mod mouse;
mod offers;
mod order;
mod overlay;
mod overview;
mod pace;
mod removal_stages;
mod scans;
mod time;
mod trashing;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;
use ratatui::Frame;

use mouse::Click;
pub use overlay::{Overlay, OverlayKind};
use pace::Pace;

use super::dashboard::Dashboard;
use super::explorer::{Explorer, Walk};
use super::history::HistoryPage;
use super::home::Home;
use super::list::ToolList;
use super::message::{Effect, Message, Screen, Stage};
use super::overview::Overview;
use super::removal::Removal;
use super::tally::Tally;
use super::theme::Theme;
use super::view;
use crate::exit::Exit;
use crate::tool_map::ToolMap;
use keys::Action;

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
    notice_for_the_explorer: Option<Notice>,
    pub overview: Overview,
    pub history: HistoryPage,
    pub explorer: Explorer,
    pub dashboard: Dashboard,
    pub size: (u16, u16),
    pub now: Duration,
    opened: SystemTime,
    start: Screen,
    lists: ToolMap<ToolList>,
    pace: Pace,
    tally: Tally,
    needs_drawing: bool,
    last_click: Option<Click>,
    keeping: Vec<(PathBuf, usize)>,
    home: Home,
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
            notice_for_the_explorer: None,
            overview: Overview::default(),
            history: HistoryPage::default(),
            explorer: Explorer::default(),
            dashboard: Dashboard::default(),
            size: (0, 0),
            now: Duration::ZERO,
            opened,
            start,
            lists: ToolMap::build(ToolList::new),
            pace: Pace::default(),
            tally: Tally::default(),
            needs_drawing: true,
            last_click: None,
            keeping: Vec::new(),
            home: Home::default(),
        }
    }

    pub fn set_home(&mut self, folder: &Path) {
        self.home = Home::new(folder);
        for tool in Tool::ALL {
            self.list_of_mut(tool).view.home = self.home.clone();
        }
    }

    pub fn shorten_home(&self, place: &str) -> String {
        self.home.shorten(place)
    }

    pub fn write_label(&self, label: &str) -> String {
        clean_text(self.shorten_home(label).as_ref())
    }

    pub fn open(&mut self) -> Vec<Effect> {
        self.show_screen(self.start)
    }

    pub fn update(&mut self, message: Message) -> Vec<Effect> {
        if !matches!(message, Message::Tick(_) | Message::Drawn(_)) {
            self.needs_drawing = true;
        }
        let effects = match message {
            Message::Tick(now) => {
                self.advance_time(now);
                return Vec::new();
            }
            Message::Drawn(now) => {
                self.pace.note_drawing(now);
                self.note_drawn_rows();
                return Vec::new();
            }
            Message::Key(key, read_at) => self.react_to_key(key, read_at),
            Message::Interrupt => self.act(Action::Interrupt),
            Message::Mouse(_) | Message::Paste(_) if self.pace.is_deaf(self.now) => Vec::new(),
            Message::Mouse(mouse) => self.react_to_mouse(mouse),
            Message::Paste(text) => {
                self.paste(&text);
                Vec::new()
            }
            Message::Resize(width, height) => {
                self.size = (width, height);
                self.pace.note_new_page();
                Vec::new()
            }
            Message::Scan(tool, event) => {
                self.list_of_mut(tool).record(event);
                Vec::new()
            }
            Message::ScanWaits(tool, awaited) => {
                self.list_of_mut(tool).wait_for(awaited);
                Vec::new()
            }
            Message::ScanDone(tool, result) => {
                self.finish_scan(tool, result);
                Vec::new()
            }
            Message::DiskRead(news) => {
                self.overview.take_news(news);
                Vec::new()
            }
            Message::HistoryRead(outcome) => {
                let earlier = self.history.take_history(outcome);
                earlier.map(Effect::Forget).into_iter().collect()
            }
            Message::Explorer(news) => self.take_news_of_the_explorer(news),
            Message::Sampled(sample) => {
                self.dashboard.take(sample, self.now);
                Vec::new()
            }
            Message::Kept(path, result) => {
                self.report_kept(&path, result);
                Vec::new()
            }
            Message::Apply(event) => {
                self.follow_removal(event);
                Vec::new()
            }
            Message::Applied(result) => {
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
        self.lists.of(tool)
    }

    fn list_of_mut(&mut self, tool: Tool) -> &mut ToolList {
        self.lists.of_mut(tool)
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
        let failure = match (self.start, &self.explorer.walk) {
            (Screen::Analyze, Walk::Failed(failure)) => Some(failure),
            _ => {
                let tool = self.start.find_tool();
                tool.and_then(|tool| self.list_of(tool).find_failure())
            }
        };
        self.tally.conclude(failure)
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
}
