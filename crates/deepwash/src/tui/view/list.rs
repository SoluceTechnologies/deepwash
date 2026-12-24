use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::cut_middle;
use super::item_row::ItemRow;
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{Mark, NOTHING_FOUND, NOTHING_PASSES, name_section};
use crate::run::Findings;
use crate::tui::app::{App, Focus};
use crate::tui::list::{Phase, Row, Sort, ToolList};
use crate::tui::message::Screen;
use crate::tui::text;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(list) = app.find_list() else {
        return draw_what_comes_later(app, page, area);
    };
    match &list.phase {
        Phase::Failed(failure) => {
            let danger = app.theme.palette.danger;
            let lines = failure.message.lines();
            let lines = lines.flat_map(|line| {
                let line = clean_text(line.as_ref());
                wrap_with_mark(" ! ", &line, area.width.into(), danger)
            });
            page.put_all(area, lines);
        }
        Phase::Scanning { awaited, .. } if list.view.rows.is_empty() => {
            page.put_all(
                area,
                describe_scan(app, awaited.as_deref(), area.width.into()),
            );
        }
        Phase::NotStarted => {}
        Phase::Scanning { .. } | Phase::Ready => draw_rows(app, list, page, area),
    }
}

fn describe_scan(app: &App, awaited: Option<&str>, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let scanning = Line::from(vec![
        Span::styled(
            format!(" {} ", app.choose_frame_of_spinner()),
            palette.title,
        ),
        Span::raw(text::SCANNING),
    ]);
    let awaited = awaited.map(|awaited| {
        let is_remote = awaited.contains("REMOTE ");
        let style = if is_remote {
            palette.danger
        } else {
            palette.faint
        };
        wrap_styled(&clean_text(awaited.as_ref()), width, style)
    });
    let blank = Line::raw("");
    [scanning, blank]
        .into_iter()
        .chain(awaited.into_iter().flatten())
        .collect()
}

fn draw_rows(app: &App, list: &ToolList, page: &mut Page, area: Rect) {
    let view = &list.view;
    if view.rows.is_empty() {
        let plan = &list.findings.plan;
        let message = if !plan.items.is_empty() {
            text::NOTHING_MATCHES
        } else if plan.hidden.is_empty() {
            NOTHING_FOUND.trim()
        } else {
            NOTHING_PASSES.trim()
        };
        page.put_all(
            area,
            wrap_styled(message, area.width.into(), app.theme.palette.accent),
        );
        return;
    }
    let rows = view.rows.iter().enumerate().skip(view.first_row);
    let lines = rows.take(area.height.into());
    let lines: Vec<Line> = lines
        .map(|(index, row)| write_row(app, list, *row, index == view.cursor, area))
        .collect();
    page.put_all(area, lines);
}

fn write_row(
    app: &App,
    list: &ToolList,
    row: Row,
    is_at_cursor: bool,
    area: Rect,
) -> Line<'static> {
    let items = &list.findings.plan.items;
    match row {
        Row::Title(position) => {
            let title = items.get(position).map_or("", |item| &item.group);
            write_title(app, &list.findings, title, area.width.into())
        }
        Row::Item(position) => {
            let Some(item) = items.get(position) else {
                return Line::raw("");
            };
            let is_ready = list.is_ready();
            let mark = Mark::choose(item, list.ticks.holds(position));
            let row = ItemRow {
                item,
                findings: &list.findings,
                mark: is_ready.then_some(mark),
                is_at_cursor: is_at_cursor && app.focus == Focus::Panel,
                names_its_group: !is_ready || list.view.sort != Sort::Grouped,
            };
            row.write(app, area)
        }
    }
}

pub fn clean_title(findings: &Findings, title: &str) -> String {
    let engine = findings.find_only_engine();
    let title = engine.map_or(title, |engine| name_section(title, engine));
    clean_text(title.as_ref())
}

pub fn write_title(app: &App, findings: &Findings, title: &str, width: usize) -> Line<'static> {
    let title = clean_title(findings, title);
    let title = cut_middle(&title, width.saturating_sub(2), &app.theme.symbols);
    Line::styled(format!(" {title}"), app.theme.palette.title)
}

fn draw_what_comes_later(app: &App, page: &mut Page, area: Rect) {
    let advice = if app.screen == Screen::History {
        text::USE_THE_HISTORY_COMMAND
    } else {
        text::USE_THE_OVERVIEW_LATER
    };
    let palette = &app.theme.palette;
    let width = usize::from(area.width);
    let lines = wrap_styled(text::COMES_LATER, width, palette.title);
    let advice = wrap_styled(advice, width, palette.faint);
    page.put_all(area, lines.into_iter().chain(advice));
}
