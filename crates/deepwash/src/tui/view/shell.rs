use deepwash_core::model::Tool;
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};

use super::areas::Areas;
use super::banners::list_banners;
use super::fitting::measure;
use super::footer::write_footer;
use super::page::Page;
use super::title::draw_title;
use crate::tui::app::{App, Focus};
use crate::tui::explorer::Walk;
use crate::tui::list::Phase;
use crate::tui::message::{Screen, Stage};
use crate::tui::text;

const FIRST_LINE_OF_THE_SCREENS: usize = 2;

pub fn draw_around(app: &App, page: &mut Page, areas: &Areas) {
    if let Some(area) = areas.sidebar {
        draw_sidebar(app, page, area);
    }
    if let Some(area) = areas.menu {
        draw_menu(app, page, area);
    }
    draw_title(app, page, areas.title);
    let width = usize::from(areas.body.width);
    page.put_all(
        areas.banners,
        list_banners(app, width, areas.banners.height.into()),
    );
    page.put_rule(areas.footer, 0);
    page.put(
        areas.footer,
        1,
        &write_footer(app, width, areas.details.is_some()),
    );
    if let Some(area) = areas.sidebar {
        join_rules(page, area, areas);
    }
}

fn draw_sidebar(app: &App, page: &mut Page, area: Rect) {
    let palette = app.theme.palette;
    let symbols = app.theme.symbols;
    let inside = Rect {
        width: area.width - 1,
        ..area
    };
    let name = Line::from(vec![
        Span::styled(format!(" {} {}", symbols.wave, text::NAME), palette.title),
        Span::styled(format!(" {}", env!("CARGO_PKG_VERSION")), palette.faint),
    ]);
    page.put(inside, 0, &name);
    page.put_rule(inside, 1);
    for (index, screen) in Screen::ALL.into_iter().enumerate() {
        let line = FIRST_LINE_OF_THE_SCREENS + index;
        let is_pointed = app.focus == Focus::Sidebar && app.pointed == screen;
        let is_open = app.screen == screen;
        let pointer = if is_open || is_pointed {
            symbols.pointer
        } else {
            " "
        };
        let status = say_status(app, screen);
        let start = format!("{pointer} {} {}", index + 1, screen.name());
        let room = usize::from(inside.width).saturating_sub(measure(&start) + 1);
        let status = fit_status(status, room);
        let status = format!(" {status:>room$}");
        let style = if is_pointed {
            palette.cursor
        } else if is_open {
            palette.title
        } else {
            ratatui::style::Style::new()
        };
        let style_of_the_status = if is_pointed { style } else { palette.size };
        let entry = vec![
            Span::styled(start, style),
            Span::styled(status, style_of_the_status),
        ];
        page.put(inside, line, &Line::from(entry));
    }
    let edge = Rect {
        x: area.x + inside.width,
        width: 1,
        ..area
    };
    let lines = (0..area.height).map(|_| Line::styled(symbols.vertical, palette.accent));
    page.put_all(edge, lines);
}

fn join_rules(page: &mut Page, sidebar: Rect, areas: &Areas) {
    let symbols = page.theme.symbols;
    let style = page.theme.palette.accent;
    let edge = Rect {
        x: sidebar.x + sidebar.width - 1,
        y: 0,
        width: 1,
        height: sidebar.height,
    };
    let below_the_title = Line::styled(symbols.crossing, style);
    page.put(edge, usize::from(areas.title.y) + 1, &below_the_title);
    let above_the_footer = Line::styled(symbols.branch, style);
    page.put(edge, areas.footer.y.into(), &above_the_footer);
}

fn fit_status(status: String, room: usize) -> String {
    if measure(&status) < room {
        format!("{status} ")
    } else {
        status
    }
}

fn say_status(app: &App, screen: Screen) -> String {
    let Some(list) = screen.find_tool().map(|tool| app.list_of(tool)) else {
        return match screen {
            Screen::Analyze => say_status_of_the_explorer(&app.explorer.walk).into(),
            _ => String::new(),
        };
    };
    if let Some(status) = say_status_of_a_removal(app, list.tool) {
        return status.into();
    }
    match &list.phase {
        Phase::NotStarted => String::new(),
        Phase::Scanning { .. } => "scanning".into(),
        Phase::Failed(_) => "problem".into(),
        Phase::Ready => app.theme.symbols.write_short_size(list.total),
    }
}

fn say_status_of_the_explorer(walk: &Walk) -> &'static str {
    match walk {
        Walk::NotStarted | Walk::Ended => "",
        Walk::Walking => "reading",
        Walk::Failed(_) => "problem",
    }
}

fn say_status_of_a_removal(app: &App, tool: Tool) -> Option<&'static str> {
    let removal = app.removal.as_ref()?;
    if removal.approved.tool != tool {
        return None;
    }
    match app.stage {
        Stage::Progress => Some(text::NOW_REMOVING),
        Stage::Result => Some(text::REMOVAL_ENDED),
        Stage::List | Stage::Review | Stage::Confirm => None,
    }
}

fn draw_menu(app: &App, page: &mut Page, area: Rect) {
    let palette = &app.theme.palette;
    let mut spans = vec![Span::styled(
        format!(" {}", app.theme.symbols.wave),
        palette.title,
    )];
    for (index, screen) in Screen::ALL.into_iter().enumerate() {
        let is_open = app.screen == screen;
        let is_pointed = app.focus == Focus::Sidebar && app.pointed == screen;
        let entry = if is_open {
            format!("[{} {}]", index + 1, screen.name())
        } else {
            format!(" {} {} ", index + 1, screen.name())
        };
        let style = if is_pointed {
            palette.cursor
        } else if is_open {
            palette.title
        } else {
            palette.faint
        };
        spans.push(Span::raw(" "));
        spans.push(Span::styled(entry, style));
    }
    page.put(area, 0, &Line::from(spans));
}

pub fn find_screen_at(areas: &Areas, position: Position) -> Option<Screen> {
    let inside = areas.sidebar.filter(|area| area.contains(position))?;
    let line = usize::from(position.y - inside.y).checked_sub(FIRST_LINE_OF_THE_SCREENS)?;
    Screen::ALL.get(line).copied()
}
