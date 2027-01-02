use ratatui::layout::Rect;

use super::areas::Areas;
use super::documents::list_overlay_lines;
use super::{dashboard, history, overview, progress, question, result, review};
use crate::tui::app::App;
use crate::tui::message::{Screen, Stage};

fn shows_the_overview(app: &App) -> bool {
    app.screen == Screen::Overview && app.overlay.is_none() && app.stage == Stage::List
}

pub fn count_tools_above(app: &App, areas: &Areas) -> usize {
    if shows_the_overview(app) {
        overview::count_tools_above(app, areas.body)
    } else {
        0
    }
}

pub fn count_lines_below(app: &App, areas: &Areas) -> usize {
    let width = usize::from(areas.body.width);
    let height = usize::from(areas.body.height);
    let is_history = app.screen == Screen::History && app.stage == Stage::List;
    if is_history && app.overlay.is_none() {
        return history::count_items_below(app, areas.body);
    }
    if shows_the_overview(app) {
        return overview::count_tools_below(app, areas.body);
    }
    let (all, first, room) = if let Some(overlay) = app.overlay {
        let count = list_overlay_lines(app, overlay.kind, width).len();
        (count, overlay.first_line, height)
    } else if app.stage == Stage::List && app.screen == Screen::Status {
        let (count, room) = dashboard::count_lines(app, areas.body);
        (count, app.dashboard.first_line, room)
    } else if app.stage == Stage::List && app.screen == Screen::Analyze {
        let page = app.explorer.page();
        let count = if app.explorer.has_a_folder() {
            page.rows.len()
        } else {
            0
        };
        (count, page.first_row, height)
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

pub fn count_lines_of_a_removal(app: &App, body: Rect) -> (usize, usize) {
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
