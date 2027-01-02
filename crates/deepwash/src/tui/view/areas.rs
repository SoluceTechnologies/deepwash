use ratatui::layout::Rect;

use super::banners::list_banners;
use super::menu::write_menu;
use super::notice::wrap_notice;
use crate::tui::app::App;
use crate::tui::message::{Screen, Stage};

const LEAST_SIZE: (u16, u16) = (60, 16);
const LEAST_WIDTH_FOR_A_SIDEBAR: u16 = 90;
const WIDTH_OF_THE_SIDEBAR: u16 = 25;
const LINES_OF_THE_FOOTER: u16 = 2;
const LEAST_LINES_OF_THE_BODY: u16 = 5;
const LEAST_LINES_BESIDE_A_NOTICE: u16 = 2;
const LEAST_BODY_WITH_DETAILS: u16 = 15;
const LEAST_BODY_WITH_LONG_DETAILS: u16 = 22;
const LINES_ABOUT_AN_ENTRY: u16 = 5;

#[derive(Debug, Clone, Copy)]
pub struct Areas {
    pub sidebar: Option<Rect>,
    pub menu: Option<Rect>,
    pub title: Rect,
    pub banners: Rect,
    pub body: Rect,
    pub details: Option<Rect>,
    pub notice: Rect,
    pub footer: Rect,
}

pub fn is_too_small(size: (u16, u16)) -> bool {
    size.0 < LEAST_SIZE.0 || size.1 < LEAST_SIZE.1
}

pub fn tell_least_size() -> (u16, u16) {
    LEAST_SIZE
}

struct Column {
    left: Rect,
}

impl Column {
    fn take_top(&mut self, lines: u16) -> Rect {
        let lines = lines.min(self.left.height);
        let top = Rect {
            height: lines,
            ..self.left
        };
        self.left.y += lines;
        self.left.height -= lines;
        top
    }

    fn take_bottom(&mut self, lines: u16) -> Rect {
        let lines = lines.min(self.left.height);
        self.left.height -= lines;
        Rect {
            y: self.left.y + self.left.height,
            height: lines,
            ..self.left
        }
    }
}

fn cover_bottom(whole: Rect, lines: u16) -> Rect {
    let lines = lines.min(whole.height);
    Rect {
        y: whole.y + whole.height - lines,
        height: lines,
        ..whole
    }
}

pub fn has_sidebar(width: u16) -> bool {
    width >= LEAST_WIDTH_FOR_A_SIDEBAR
}

pub fn arrange(app: &App, whole: Rect) -> Areas {
    let has_sidebar = has_sidebar(whole.width);
    let sidebar_width = if has_sidebar { WIDTH_OF_THE_SIDEBAR } else { 0 };
    let mut panel = Column {
        left: Rect {
            x: whole.x + sidebar_width,
            width: whole.width - sidebar_width,
            ..whole
        },
    };
    let sidebar = has_sidebar.then_some(Rect {
        width: sidebar_width,
        ..whole
    });
    let menu = (!has_sidebar).then(|| {
        let lines = write_menu(app).len();
        panel.take_top(u16::try_from(lines).unwrap_or(1))
    });
    let title = panel.take_top(2);
    let footer = panel.take_bottom(LINES_OF_THE_FOOTER);
    let width = usize::from(panel.left.width);
    let count_lines = |lines: usize| u16::try_from(lines).unwrap_or(u16::MAX);
    let most_banners = panel.left.height.saturating_sub(LEAST_LINES_OF_THE_BODY);
    let banners = list_banners(app, width, most_banners.into());
    let banners = panel.take_top(count_lines(banners.len()));
    let most_of_notice = panel
        .left
        .height
        .saturating_sub(LEAST_LINES_BESIDE_A_NOTICE);
    let notice = wrap_notice(app, width, most_of_notice.into());
    let lines_of_notice = count_lines(notice.len());
    let notice = if app.stage == Stage::List {
        cover_bottom(panel.left, lines_of_notice)
    } else {
        panel.take_bottom(lines_of_notice)
    };
    let is_exploring = app.screen == Screen::Analyze;
    let lines_of_details = match panel.left.height {
        LEAST_BODY_WITH_DETAILS.. if is_exploring => LINES_ABOUT_AN_ENTRY,
        LEAST_BODY_WITH_LONG_DETAILS.. => 9,
        LEAST_BODY_WITH_DETAILS.. => 6,
        _ => 0,
    };
    let list = app.find_list().filter(|list| list.is_ready());
    let has_entry = is_exploring && app.explorer.find_at_cursor().is_some();
    let has_item = has_entry || list.is_some_and(|list| list.find_item_at_cursor().is_some());
    let shows_details = app.stage == Stage::List && app.overlay.is_none() && has_item;
    let details =
        (shows_details && lines_of_details > 0).then(|| panel.take_bottom(lines_of_details));
    Areas {
        sidebar,
        menu,
        title,
        banners,
        body: panel.left,
        details,
        notice,
        footer,
    }
}
