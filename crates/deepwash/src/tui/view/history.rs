use deepwash_core::journal::{ItemRecord, Outcome};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, wrap};
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{NO_REMOVAL_YET, Painter, describe_record};
use crate::tui::app::{App, Focus};
use crate::tui::history::{Heights, OpenedRun, Place, RunLine};
use crate::tui::text;

const WIDTH_OF_A_WORD: usize = 7;
const WIDTH_OF_A_TOOL: usize = "installer".len();

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let palette = &app.theme.palette;
    let width = usize::from(area.width);
    let runs = match &app.history.outcome {
        None => {
            let reading = format!("{} {}", app.choose_frame_of_spinner(), text::READING);
            return page.put_all(area, wrap_styled(&reading, width, palette.accent));
        }
        Some(Err(problem)) => {
            return page.put_all(area, wrap_with_mark(" ! ", problem, width, palette.danger));
        }
        Some(Ok(history)) => &history.lines,
    };
    if app.history.opened.is_some() {
        return draw_opened_run(app, page, area);
    }
    if runs.is_empty() {
        return page.put_all(area, wrap_styled(NO_REMOVAL_YET, width, palette.accent));
    }
    let rows = runs.iter().enumerate().skip(app.history.first_row);
    let rows = rows.take(area.height.into());
    let rows = rows.map(|(index, run)| write_run(app, run, index == app.history.cursor, width));
    page.put_all(area, rows.collect::<Vec<_>>());
}

fn write_run(app: &App, run: &RunLine, is_at_cursor: bool, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let symbols = &app.theme.symbols;
    let pointer = if is_at_cursor { symbols.pointer } else { " " };
    let start = format!(
        "{pointer} {}  {:<WIDTH_OF_A_TOOL$}  ",
        run.date,
        cut_end(&run.tool, WIDTH_OF_A_TOOL, symbols)
    );
    let room = width.saturating_sub(start.chars().count() + 1);
    let results = cut_end(&symbols.replace_signs(&run.results), room, symbols);
    let line = Line::from(vec![
        Span::styled(start, palette.title),
        Span::raw(format!("{results:<room$} ")),
    ]);
    if is_at_cursor && app.focus == Focus::Panel {
        line.patch_style(palette.cursor)
    } else {
        line
    }
}

pub fn list_banners(app: &App, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    if let Some((run, _, _)) = app.history.find_opened() {
        let title = app.theme.symbols.replace_signs(&run.title);
        return wrap_styled(&title, width, palette.accent);
    }
    let history = app.history.find_history();
    let note = history.and_then(|history| history.note.as_deref());
    let note = note.map(|note| wrap_with_mark(" ! ", note, width, palette.danger));
    note.unwrap_or_default()
}

fn draw_opened_run(app: &App, page: &mut Page, area: Rect) {
    let Some((_, run, place)) = app.history.find_opened() else {
        return;
    };
    let width = usize::from(area.width);
    let items = run.items.iter().skip(place.item);
    let lines = items.flat_map(|item| write_item(app, item, width));
    page.put_all(area, lines.skip(place.line));
}

fn write_item(app: &App, item: &ItemRecord, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let style = match &item.outcome {
        Some(Outcome::Removed | Outcome::Trashed) => palette.success,
        Some(Outcome::Skipped(_)) => palette.size,
        Some(Outcome::Failed(_)) | None => palette.danger,
    };
    let painter = app.theme.symbols.choose_painter();
    let lines = list_lines_of(item, painter, width).into_iter();
    lines
        .map(|(word, line)| {
            Line::from(vec![
                Span::styled(format!(" {word:<WIDTH_OF_A_WORD$}  "), style),
                Span::raw(line),
            ])
        })
        .collect()
}

fn list_lines_of(item: &ItemRecord, painter: Painter, width: usize) -> Vec<(String, String)> {
    let described = describe_record(item, painter);
    let (word, name) = described.split_once("  ").unwrap_or_default();
    let mut lines = Vec::new();
    for sentence in name.lines().map(str::trim_start) {
        let word = if lines.is_empty() { word } else { "" };
        let start = 1 + WIDTH_OF_A_WORD.max(word.len()) + 2;
        for line in wrap(sentence, width.saturating_sub(start + 1)) {
            let word = if lines.is_empty() { word } else { "" };
            lines.push((word.to_string(), line));
        }
    }
    lines
}

fn move_place(app: &App, area: Rect, distance: isize) -> Option<Place> {
    let (_, run, place) = app.history.find_opened()?;
    let width = usize::from(area.width);
    let painter = app.theme.symbols.choose_painter();
    let measure = |index: usize| {
        let item = run.items.get(index);
        item.map_or(0, |item| list_lines_of(item, painter, width).len())
    };
    let heights = Heights {
        count: run.items.len(),
        room: area.height.into(),
        measure,
    };
    Some(heights.move_from(place, distance))
}

pub fn scroll_opened_run(app: &mut App, area: Rect, distance: isize) {
    let place = move_place(app, area, distance);
    if let Some(OpenedRun { place: kept, .. }) = &mut app.history.opened {
        *kept = place.unwrap_or_default();
    }
}

pub fn count_items_below(app: &App, area: Rect) -> usize {
    let Some((_, run, place)) = app.history.find_opened() else {
        let seen = app.history.first_row + usize::from(area.height);
        return app.history.count_runs().saturating_sub(seen);
    };
    let width = usize::from(area.width);
    let painter = app.theme.symbols.choose_painter();
    let mut room = usize::from(area.height) + place.line;
    let mut below = run.items.len().saturating_sub(place.item);
    for item in run.items.iter().skip(place.item) {
        let height = list_lines_of(item, painter, width).len();
        if height > room {
            break;
        }
        room -= height;
        below -= 1;
    }
    below
}
