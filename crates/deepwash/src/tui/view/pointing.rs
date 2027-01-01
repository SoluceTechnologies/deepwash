use std::ops::Range;

use deepwash_core::model::Tool;
use ratatui::layout::{Position, Rect};

use super::areas::{Areas, arrange};
use super::{measure_window, overview, shell};
use crate::tui::app::App;
use crate::tui::explorer::{Sight, Walk};
use crate::tui::message::{Screen, Stage};

const WIDTH_OF_THE_BOX: u16 = 5;

pub fn find_sight_of_the_entries(app: &App) -> Option<Sight> {
    let is_shown = app.screen == Screen::Analyze
        && app.stage == Stage::List
        && app.overlay.is_none()
        && app.explorer.has_a_folder()
        && !app.is_too_small();
    let areas = is_shown.then(|| arrange(app, measure_window(app)))?;
    Some(Sight {
        top: (areas.body.x, areas.body.y),
        first_row: app.explorer.page().first_row,
    })
}

pub fn find_rows_in_sight(app: &App) -> Range<usize> {
    let sight = find_sight_of_the_entries(app);
    let Some(sight) = sight.filter(|_| app.explorer.walk == Walk::Ended) else {
        return 0..0;
    };
    let areas = arrange(app, measure_window(app));
    sight.first_row..sight.first_row + count_free_lines(&areas)
}

fn count_free_lines(areas: &Areas) -> usize {
    let Areas { body, notice, .. } = areas;
    usize::from(body.height.min(notice.y.saturating_sub(body.y)))
}

pub fn is_cursor_in_sight(app: &App) -> bool {
    let areas = arrange(app, measure_window(app));
    let (first_row, cursor) = if app.screen == Screen::Analyze {
        let page = app.explorer.page();
        (page.first_row, page.cursor)
    } else if let Some(list) = app.find_list() {
        (list.view.first_row, list.view.cursor)
    } else {
        return true;
    };
    (first_row..first_row + count_free_lines(&areas)).contains(&cursor)
}

pub fn find_row_at(app: &App, column: u16, line: u16) -> Option<usize> {
    let body = find_line_of_the_body(app, column, line)?;
    Some(app.find_list()?.view.first_row + usize::from(line - body.y))
}

pub fn find_entry_at(app: &App, column: u16, line: u16) -> Option<(usize, bool)> {
    let body = find_line_of_the_body(app, column, line)?;
    let row = app.explorer.page().first_row + usize::from(line - body.y);
    let is_on_the_box = column < body.x + WIDTH_OF_THE_BOX;
    (app.screen == Screen::Analyze).then_some((row, is_on_the_box))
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

pub fn find_screen_at(app: &App, column: u16, line: u16) -> Option<Screen> {
    let areas = arrange(app, measure_window(app));
    shell::find_screen_at(&areas, Position::new(column, line))
}
