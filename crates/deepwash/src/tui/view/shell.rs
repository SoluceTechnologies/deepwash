use deepwash_core::model::Tool;
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};

use super::areas::Areas;
use super::banners::list_banners;
use super::fitting::measure;
use super::footer::write_footer;
use super::page::Page;
use crate::out::words::{describe_tool, say_count};
use crate::tui::app::{App, Focus, OverlayKind};
use crate::tui::list::Phase;
use crate::tui::message::{Screen, Stage};
use crate::tui::text;

const FIRST_LINE_OF_THE_SCREENS: usize = 2;
const SPACE_BEFORE_THE_STATE: usize = 2;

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
        return String::new();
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
    let names = Screen::ALL.into_iter().map(|screen| measure(screen.name()));
    let has_room = names.map(|name| name + 5).sum::<usize>() + 2 <= area.width.into();
    let (wave, space) = if has_room {
        (format!(" {}", app.theme.symbols.wave), " ")
    } else {
        (String::new(), "")
    };
    let mut spans = vec![Span::styled(wave, palette.title)];
    for (index, screen) in Screen::ALL.into_iter().enumerate() {
        let is_open = app.screen == screen;
        let is_pointed = app.focus == Focus::Sidebar && app.pointed == screen;
        let entry = if is_open {
            format!("[{} {}]", index + 1, screen.name())
        } else {
            format!("{space}{} {}{space}", index + 1, screen.name())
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

fn draw_title(app: &App, page: &mut Page, area: Rect) {
    let right = write_state_of_the_list(app);
    let width_of_right = right.as_ref().map_or(0, |right| right.width() + 1);
    let room = usize::from(area.width).saturating_sub(width_of_right + SPACE_BEFORE_THE_STATE);
    let mut title = write_place(app);
    let description = format!("  {}", describe_screen(app.screen));
    let is_at_home = app.overlay.is_none() && app.stage == Stage::List;
    if is_at_home && title.width() + measure(&description) <= room {
        title.push_span(Span::styled(description, app.theme.palette.faint));
    }
    page.put(area, 0, &title);
    if let Some(right) = right {
        page.put_right(area, 0, &right);
    }
    page.put_rule(area, 1);
}

fn write_place(app: &App) -> Line<'static> {
    let place = match (&app.overlay, app.stage) {
        (Some(overlay), _) => Some(match overlay.kind {
            OverlayKind::Help => "help",
            OverlayKind::Details => "details",
            OverlayKind::Messages => "messages",
        }),
        (None, Stage::List) => None,
        (None, Stage::Review) => Some("review"),
        (None, Stage::Confirm) => Some("confirm"),
        (None, Stage::Progress) => Some("removing"),
        (None, Stage::Result) => Some("result"),
    };
    let crumb = app.theme.symbols.crumb;
    let place = place.map_or(String::new(), |place| format!(" {crumb} {place}"));
    let name = app.screen.name();
    Line::from(Span::styled(
        format!(" {name}{place}"),
        app.theme.palette.title,
    ))
}

fn write_state_of_the_list(app: &App) -> Option<Line<'static>> {
    let palette = &app.theme.palette;
    let list = app.find_list()?;
    if list.is_scanning() {
        let found = say_count(list.findings.plan.items.len(), "item");
        let spinner = app.choose_frame_of_spinner();
        let scanning = format!("{spinner} {} {found}", text::LOOKING);
        return Some(Line::styled(scanning, palette.accent));
    }
    let is_before_the_removal = matches!(app.stage, Stage::List | Stage::Review | Stage::Confirm);
    if !list.is_ready() || !is_before_the_removal {
        return None;
    }
    let count = say_count(list.ticks.count(), "item");
    Some(Line::from(vec![
        Span::raw(format!("{count} selected, ")),
        Span::styled(app.theme.symbols.write_size(list.total), palette.size),
    ]))
}

fn describe_screen(screen: Screen) -> &'static str {
    match screen.find_tool() {
        Some(tool) => describe_tool(tool),
        None if screen == Screen::History => text::ABOUT_HISTORY,
        None => text::ABOUT_THE_OVERVIEW,
    }
}

pub fn find_screen_at(areas: &Areas, position: Position) -> Option<Screen> {
    let inside = areas.sidebar.filter(|area| area.contains(position))?;
    let line = usize::from(position.y - inside.y).checked_sub(FIRST_LINE_OF_THE_SCREENS)?;
    Screen::ALL.get(line).copied()
}
