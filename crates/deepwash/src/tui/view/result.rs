use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::fitting::{cut_middle, measure};
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{describe_report, name_outcome, name_section, say_what_it_freed};
use crate::out::words::name_source_of_applications;
use crate::run::say_history_is_incomplete;
use crate::tui::app::App;
use crate::tui::removal::{DoneItem, INDENT, Removal, ResultRow};

const LEAST_ROOM_FOR_A_GROUP: usize = 24;

pub fn count_lines(app: &App, removal: &Removal, body: Rect) -> (usize, usize) {
    let head = write_head_of_result(app, removal, body.width.into()).len();
    (head + removal.result_rows.len(), body.height.into())
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(removal) = &app.removal else {
        return;
    };
    let head = write_head_of_result(app, removal, area.width.into());
    let write = |row: &ResultRow| match row {
        ResultRow::Reason(line) => Line::raw(format!("{}{line}", " ".repeat(INDENT))),
        ResultRow::Item(index) => removal.done.get(*index).map_or(Line::raw(""), |done| {
            write_done(app, removal, done, area.width.into())
        }),
    };
    let rows = &removal.result_rows;
    page.put_scrolled(area, removal.first_row, head, rows, write);
}

fn write_head_of_result(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let mut lines = match &removal.outcome {
        None => Vec::new(),
        Some(Err(failure)) => {
            let message = failure.message.lines();
            let message =
                message.flat_map(|line| wrap_with_mark(" ! ", line, width, palette.danger));
            let end = wrap_styled(
                removal.way_out.say_that_nothing_went(),
                width,
                palette.title,
            );
            message.chain(end).collect()
        }
        Some(Ok(report)) => {
            let trash = report.in_trash_at.as_deref();
            let trash = trash.map(|trash| app.shorten_home(&trash.to_string_lossy()).into());
            let shown = Report {
                in_trash_at: trash,
                ..report.clone()
            };
            let painter = app.theme.symbols.choose_painter();
            let described = describe_report(&shown, removal.way_out, painter);
            let mut sentences = described.trim().lines();
            let first = sentences.next().unwrap_or_default();
            let mut lines = wrap_styled(first, width, palette.title);
            lines.extend(sentences.flat_map(|line| wrap_styled(line, width, Style::new())));
            let lost = report.journal_turned_off.as_deref();
            let lost = lost.map(say_history_is_incomplete);
            lines.extend(lost.into_iter().flat_map(|line| {
                wrap_with_mark(" ! ", &clean_text(line.as_ref()), width, palette.danger)
            }));
            lines
        }
    };
    lines.push(Line::raw(""));
    lines
}

pub fn write_done(app: &App, removal: &Removal, done: &DoneItem, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let (word, reason) = name_outcome(&done.result.outcome, removal.approved.findings.way_out);
    let style = match done.result.outcome {
        Outcome::Removed | Outcome::Trashed => palette.success,
        Outcome::Skipped(_) => palette.size,
        Outcome::Failed(_) => palette.danger,
    };
    let findings = &removal.approved.findings;
    let item = done
        .position
        .and_then(|position| findings.plan.items.get(position));
    let label = app.write_label(removal.find_label(&done.id));
    let group = item.map_or("", |item| match item.tool {
        Tool::Uninstall => name_source_of_applications(&item.group),
        _ => item.group.as_str(),
    });
    let engine = findings.find_only_engine();
    let group = engine.map_or(group, |engine| name_section(group, engine));
    let group = clean_text(app.shorten_home(group).as_ref());
    let freed = match reason {
        None if findings.way_out.is_about_tasks() => String::new(),
        None => say_what_it_freed(&done.result, app.theme.symbols.choose_painter()),
        Some(_) => String::new(),
    };
    let symbols = &app.theme.symbols;
    let start = format!(" {word:<7} ");
    let room = width.saturating_sub(measure(&start) + measure(&freed) + 3);
    let label = cut_middle(&label, room, symbols);
    let left = room.saturating_sub(measure(&label) + 2);
    let group = if left >= LEAST_ROOM_FOR_A_GROUP || measure(&group) <= left {
        cut_middle(&group, left, symbols)
    } else {
        String::new()
    };
    let end = if freed.is_empty() {
        String::new()
    } else {
        format!("  {freed}")
    };
    Line::from(vec![
        Span::styled(start, style),
        Span::raw(label),
        Span::styled(end, palette.size),
        Span::styled(format!("  {group}"), palette.faint),
    ])
}
