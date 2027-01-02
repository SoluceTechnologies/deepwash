use deepwash_core::model::{Item, Tool};
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::{cut_middle, measure};
use super::item_row::ItemRow;
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::name_state_of_an_application;
use crate::out::text::{COULD_BE_FREED, Mark, NOTHING_FOUND, NOTHING_PASSES, name_section};
use crate::out::words::name_family;
use crate::run::{Findings, find_rule, is_left_behind};
use crate::tui::app::{App, Focus};
use crate::tui::list::{Phase, Row, Sort, ToolList, name_group};
use crate::tui::text;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(list) = app.find_list() else {
        return;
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
        Span::raw(app.choose_way_out().say_scanning()),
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
        Row::Family(position) => items.get(position).map_or(Line::raw(""), |item| {
            write_family(app, list, item, area.width.into())
        }),
        Row::Title(position) => {
            let engines = &list.findings.engines;
            let title = items
                .get(position)
                .map_or(String::new(), |item| match item.tool {
                    Tool::Uninstall => name_state_of_an_application(item).into(),
                    _ => name_group(item, list.view.grouping, engines),
                });
            write_title(app, list, &title, area.width.into())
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
                names_its_group: !is_left_behind(item)
                    && (!is_ready || list.view.sort != Sort::Grouped),
            };
            row.write(app, area)
        }
    }
}

fn write_family(app: &App, list: &ToolList, item: &Item, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let Some(rule) = find_rule(item) else {
        return Line::styled(format!(" {}", text::NEVER_REMOVED), palette.title);
    };
    let name = format!(" {}", name_family(rule.family));
    let size = list.could_be_freed.find_family(rule.family);
    let size = app.theme.symbols.write_size(size);
    let sum = format!("{size} {COULD_BE_FREED} ");
    let room = width.saturating_sub(measure(&name));
    Line::from(vec![
        Span::styled(name, palette.title),
        Span::styled(format!("{sum:>room$}"), palette.size),
    ])
}

pub fn clean_title(app: &App, findings: &Findings, title: &str) -> String {
    let engine = findings.find_only_engine();
    let title = engine.map_or(title, |engine| name_section(title, engine));
    clean_text(app.shorten_home(title).as_ref())
}

fn write_title(app: &App, list: &ToolList, title: &str, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let stands_below_a_family = list.tool == Tool::Clean;
    let style = if stands_below_a_family {
        palette.accent
    } else {
        palette.title
    };
    let title = clean_title(app, &list.findings, title);
    let title = cut_middle(&title, width.saturating_sub(2), &app.theme.symbols);
    Line::styled(format!(" {title}"), style)
}
