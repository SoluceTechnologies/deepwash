mod areas;
mod banners;
mod details;
mod documents;
mod fitting;
mod footer;
mod history;
mod item_row;
mod list;
mod notice;
mod overview;
mod page;
mod progress;
mod question;
mod result;
mod review;
mod shell;

use deepwash_core::model::Tool;
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;

pub use areas::is_too_small;
use areas::{Areas, arrange, tell_least_size};
use documents::list_overlay_lines;
#[cfg(test)]
pub use fitting::measure;
pub use fitting::wrap;
use notice::wrap_notice;
use page::Page;

use super::app::App;
use super::message::{Screen, Stage};
use super::text;

pub fn draw(app: &App, frame: &mut Frame) {
    let whole = frame.area();
    let mut page = Page {
        buffer: frame.buffer_mut(),
        theme: &app.theme,
    };
    if is_too_small((whole.width, whole.height)) {
        draw_too_small(app, &mut page, whole);
    } else {
        let areas = arrange(app, whole);
        shell::draw_around(app, &mut page, &areas);
        draw_body(app, &mut page, &areas);
        page.cover(areas.notice);
        let (width, height) = (areas.notice.width, areas.notice.height);
        page.put_all(areas.notice, wrap_notice(app, width.into(), height.into()));
        let hidden = count_lines_below(app, &areas);
        if hidden > 0 {
            let more = format!(" {hidden} more below ");
            page.put_right(
                areas.footer,
                0,
                &Line::styled(more, app.theme.palette.accent),
            );
        }
    }
    if app.theme.symbols.is_ascii {
        keep_only_ascii(&mut page, whole);
    }
}

fn draw_body(app: &App, page: &mut Page, areas: &Areas) {
    if let Some(overlay) = &app.overlay {
        let lines = list_overlay_lines(app, overlay.kind, areas.body.width.into());
        page.put_all(areas.body, lines.into_iter().skip(overlay.first_line));
        return;
    }
    match app.stage {
        Stage::List if app.screen == Screen::Overview => overview::draw(app, page, areas.body),
        Stage::List if app.screen == Screen::History => history::draw(app, page, areas.body),
        Stage::List => {
            list::draw(app, page, areas.body);
            if let Some(area) = areas.details {
                details::draw(app, page, area);
            }
        }
        Stage::Review => review::draw(app, page, areas.body),
        Stage::Confirm => question::draw(app, page, areas.body),
        Stage::Progress => progress::draw(app, page, areas.body),
        Stage::Result => result::draw(app, page, areas.body),
    }
}

fn draw_too_small(app: &App, page: &mut Page, whole: Rect) {
    let removal = app.removal.as_ref().filter(|_| app.is_removing());
    let sentences = match removal {
        Some(removal) => text::say_too_small_while_removing(removal.done.len(), removal.count),
        None => text::say_too_small(whole.width, whole.height, tell_least_size()),
    };
    let width = usize::from(whole.width);
    let engines = app.find_list().map_or(Vec::new(), |list| {
        banners::name_remote_engines(app, list, width, whole.height.into())
    });
    let sentences = sentences.iter().flat_map(|text| fitting::wrap(text, width));
    page.put_all(whole, sentences.map(Line::raw).chain(engines));
}

fn keep_only_ascii(page: &mut Page, whole: Rect) {
    for position in whole.positions() {
        if let Some(cell) = page.buffer.cell_mut(position)
            && !cell.symbol().is_ascii()
        {
            cell.set_symbol("?");
        }
    }
}

fn measure_window(app: &App) -> Rect {
    Rect::new(0, 0, app.size.0, app.size.1)
}

fn count_lines_below(app: &App, areas: &Areas) -> usize {
    let width = usize::from(areas.body.width);
    let height = usize::from(areas.body.height);
    let is_history = app.screen == Screen::History && app.stage == Stage::List;
    if is_history && app.overlay.is_none() {
        return history::count_items_below(app, areas.body);
    }
    let (all, first, room) = if let Some(overlay) = app.overlay {
        let count = list_overlay_lines(app, overlay.kind, width).len();
        (count, overlay.first_line, height)
    } else if app.stage == Stage::List {
        let view = app.find_list().map(|list| &list.view);
        view.map_or((0, 0, 0), |view| (view.rows.len(), view.first_row, height))
    } else {
        let first = app.removal.as_ref().map_or(0, |removal| removal.first_row);
        let (count, room) = count_lines_of_a_removal(app, areas.body);
        (count, first, room)
    };
    all.saturating_sub(first + room)
}

fn count_lines_of_a_removal(app: &App, body: Rect) -> (usize, usize) {
    let Some(removal) = &app.removal else {
        return (0, 0);
    };
    match app.stage {
        Stage::List => (0, 0),
        Stage::Progress => progress::count_lines(app, body),
        Stage::Review => review::count_lines(app, removal, body),
        Stage::Confirm => question::count_lines(app, removal, body),
        Stage::Result => result::count_lines(app, removal, body),
    }
}

pub fn keep_in_sight(app: &mut App) {
    if app.is_too_small() {
        return;
    }
    let areas = arrange(app, measure_window(app));
    let height = usize::from(areas.body.height);
    let width = usize::from(areas.body.width);
    if let Some(overlay) = app.overlay {
        let count = list_overlay_lines(app, overlay.kind, width).len();
        if let Some(overlay) = &mut app.overlay {
            overlay.first_line = overlay.first_line.min(count.saturating_sub(height));
        }
    } else if app.stage == Stage::List {
        app.history.keep_cursor_in_sight(height);
        history::scroll_opened_run(app, areas.body, 0);
        if let Some(list) = app.find_list_mut() {
            list.view.keep_cursor_in_sight(height);
        }
    } else {
        lay_out_removal(app, areas.body);
        let (count, room) = count_lines_of_a_removal(app, areas.body);
        if let Some(removal) = &mut app.removal {
            removal.first_row = removal.first_row.min(count.saturating_sub(room));
        }
    }
}

fn lay_out_removal(app: &mut App, body: Rect) {
    let width = usize::from(body.width);
    let removal = app.removal.as_ref();
    let is_new_review = app.stage == Stage::Review
        && removal.is_some_and(|removal| removal.width_of_the_review != width);
    let rows = removal
        .filter(|_| is_new_review)
        .map(|removal| review::lay_out(app, removal, body));
    if let Some(removal) = &mut app.removal {
        if let Some(rows) = rows {
            removal.review_rows = rows;
            removal.width_of_the_review = width;
        }
        removal.lay_out_result(width);
    }
}

pub fn count_lines_of_a_page(app: &App) -> usize {
    if app.is_too_small() {
        return 1;
    }
    let body = arrange(app, measure_window(app)).body;
    usize::from(body.height).saturating_sub(1).max(1)
}

pub fn is_cursor_in_sight(app: &App) -> bool {
    let Areas { body, notice, .. } = arrange(app, measure_window(app));
    let Some(view) = app.find_list().map(|list| &list.view) else {
        return true;
    };
    let seen = usize::from(body.height.min(notice.y.saturating_sub(body.y)));
    let seen = view.first_row..view.first_row + seen;
    seen.contains(&view.cursor)
}

pub fn find_row_at(app: &App, column: u16, line: u16) -> Option<usize> {
    let body = find_line_of_the_body(app, column, line)?;
    Some(app.find_list()?.view.first_row + usize::from(line - body.y))
}

fn find_line_of_the_body(app: &App, column: u16, line: u16) -> Option<Rect> {
    let Areas { body, notice, .. } = arrange(app, measure_window(app));
    let place = Position::new(column, line);
    (body.contains(place) && !notice.contains(place)).then_some(body)
}

pub fn find_tool_at(app: &App, column: u16, line: u16) -> Option<Tool> {
    let body = find_line_of_the_body(app, column, line)?;
    if app.screen != Screen::Overview {
        return None;
    }
    overview::find_tool_at(app, body, line)
}

pub fn find_run_at(app: &App, column: u16, line: u16) -> Option<usize> {
    let body = find_line_of_the_body(app, column, line)?;
    let run = app.history.first_row + usize::from(line - body.y);
    let is_list = app.screen == Screen::History && app.history.opened.is_none();
    (is_list && run < app.history.count_runs()).then_some(run)
}

pub fn scroll_opened_run(app: &mut App, distance: isize) {
    let body = arrange(app, measure_window(app)).body;
    history::scroll_opened_run(app, body, distance);
}

pub fn find_screen_at(app: &App, column: u16, line: u16) -> Option<Screen> {
    let areas = arrange(app, measure_window(app));
    shell::find_screen_at(&areas, Position::new(column, line))
}
