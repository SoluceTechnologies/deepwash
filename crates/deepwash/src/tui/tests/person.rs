use std::path::Path;
use std::time::Duration;

use deepwash_core::model::{Item, Tool};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use super::caches::list_caches;
use super::installers::list_installers;
use super::objects::{build_engine, list_objects};
use super::plans::{finish, list_folders, tell_opening};
use crate::exit::{Exit, Failure};
use crate::out::way_out::WayOut;
use crate::tui::app::App;
use crate::tui::list::ToolList;
use crate::tui::message::{Effect, Message, Screen};
use crate::tui::theme::{Theme, ThemeClues};

pub const PATIENT: Duration = Duration::from_secs(3);
const HOME: &str = "/home/zoe";
const USUAL_TICK: Duration = Duration::from_millis(60);

pub struct Person {
    pub app: App,
    pub now: Duration,
}

pub fn choose_theme(change: impl FnOnce(&mut ThemeClues)) -> Theme {
    let mut clues = ThemeClues {
        terminal: "xterm-256color".into(),
        colour_support: "truecolor".into(),
        character_set: "en_GB.UTF-8".into(),
        ..ThemeClues::default()
    };
    change(&mut clues);
    clues.choose_theme(&deepwash_core::config::Config::default())
}

impl Person {
    pub fn open(screen: Screen) -> Self {
        Self::open_with(screen, choose_theme(|_| {}))
    }

    pub fn open_with(screen: Screen, theme: Theme) -> Self {
        let mut app = App::new(screen, theme, tell_opening());
        app.set_home(Path::new(HOME));
        app.open();
        app.update(Message::Resize(100, 30));
        Self {
            app,
            now: Duration::ZERO,
        }
    }

    pub fn see_folders() -> Self {
        Self::see(Tool::Purge, list_folders())
    }

    pub fn see_objects() -> Self {
        Self::see(Tool::Docker, list_objects())
    }

    pub fn see(tool: Tool, items: Vec<Item>) -> Self {
        let mut person = Self::open(Screen::of(tool).unwrap());
        person.finish_scan(tool, items);
        person
    }

    pub fn finish_scan(&mut self, tool: Tool, items: Vec<Item>) {
        let engines = if tool == Tool::Docker {
            vec![build_engine(true)]
        } else {
            Vec::new()
        };
        let mut scanned = finish(items, engines);
        scanned.findings.way_out = WayOut::of(tool);
        self.app.update(Message::ScanDone(tool, Ok(scanned)));
    }

    pub fn finish_every_scan(&mut self) {
        self.finish_scan(Tool::Clean, list_caches());
        self.finish_scan(Tool::Docker, list_objects());
        self.finish_scan(Tool::Purge, list_folders());
        self.finish_scan(Tool::Installer, list_installers());
    }

    pub fn finish_every_scan_with_a_warning(&mut self) {
        for tool in Tool::IN_THE_OVERVIEW {
            let mut scanned = finish(list_folders(), Vec::new());
            scanned.findings.warnings = vec!["something to read".into()];
            self.app.update(Message::ScanDone(*tool, Ok(scanned)));
        }
    }

    pub fn fail_every_scan(&mut self) {
        for tool in Tool::IN_THE_OVERVIEW {
            let message = "a problem that is told with many words, ".repeat(5);
            let failure = Failure::new(Exit::SomeFailed, message);
            self.app.update(Message::ScanDone(*tool, Err(failure)));
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.app.update(Message::Resize(width, height));
    }

    pub fn wait(&mut self, time: Duration) {
        let end = self.now + time;
        self.show();
        while self.now < end {
            self.now = end.min(self.now + USUAL_TICK);
            self.app.update(Message::Tick(self.now));
            self.show();
        }
    }

    pub fn stand_still(&mut self, time: Duration) {
        self.now += time;
    }

    pub fn show(&mut self) {
        if self.app.take_need_for_drawing() {
            self.app.update(Message::Drawn(self.now));
        }
    }

    pub fn send_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        self.app.update(Message::Tick(self.now));
        self.app.update(Message::Key(key, self.now))
    }

    pub fn press_now(&mut self, code: KeyCode) -> Vec<Effect> {
        self.send_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    pub fn press(&mut self, code: KeyCode) -> Vec<Effect> {
        self.wait(PATIENT);
        self.press_now(code)
    }

    pub fn open_page(&mut self, screen: Screen) -> Vec<Effect> {
        let number = u32::try_from(screen.find_number().unwrap()).unwrap();
        self.type_key(char::from_digit(number, 10).unwrap())
    }

    pub fn type_key(&mut self, letter: char) -> Vec<Effect> {
        self.press(KeyCode::Char(letter))
    }

    pub fn interrupt(&mut self) -> Vec<Effect> {
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        self.send_key(key)
    }

    pub fn click(&mut self, column: u16, row: u16) -> Vec<Effect> {
        self.wait(PATIENT);
        self.click_now(column, row)
    }

    pub fn click_now(&mut self, column: u16, row: u16) -> Vec<Effect> {
        self.app.update(Message::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }))
    }

    pub fn list(&self) -> &ToolList {
        self.app.find_list().unwrap()
    }

    pub fn list_ticked(&self) -> Vec<&str> {
        let findings = &self.list().findings;
        let ticked = findings.iterate_ticked();
        ticked.map(|item| item.id.as_str()).collect()
    }

    pub fn name_item_at_cursor(&self) -> &str {
        &self.list().find_item_at_cursor().unwrap().1.id
    }

    pub fn go_to(&mut self, wanted: &str) {
        self.press(KeyCode::Home);
        for _ in 0..self.list().view.rows.len() {
            if self.name_item_at_cursor().contains(wanted) {
                return;
            }
            self.press(KeyCode::Down);
        }
        panic!("{wanted} is not in the list");
    }

    pub fn read_notice(&self) -> String {
        let notice = self.app.notice.as_ref();
        let text = notice.map_or("", |notice| &notice.text);
        write_separators_alike(text)
    }

    pub fn draw(&self) -> Buffer {
        let (width, height) = self.app.size;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let drawn = terminal.draw(|frame| self.app.draw(frame)).unwrap();
        drawn.buffer.clone()
    }

    pub fn look(&self) -> String {
        write_down(&self.draw())
    }
}

pub fn write_down(buffer: &Buffer) -> String {
    let width = usize::from(buffer.area.width);
    let mut text = String::new();
    for cells in buffer.content.chunks(width) {
        let mut line = String::new();
        let mut covered = 0;
        for cell in cells {
            if covered > 0 {
                covered -= 1;
                continue;
            }
            line.push_str(cell.symbol());
            covered = crate::tui::view::measure(cell.symbol()).saturating_sub(1);
        }
        text.push_str(line.trim_end());
        text.push('\n');
    }
    write_separators_alike(&text)
}

pub fn write_separators_alike(text: &str) -> String {
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into()
    }
}
