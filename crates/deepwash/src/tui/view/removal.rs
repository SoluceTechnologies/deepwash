use deepwash_core::journal::Outcome;
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::fitting::{cut_middle, measure};
use super::item_row::ItemRow;
use super::list::write_title;
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{Mark, describe_report, name_outcome, name_section};
use crate::out::words::say_size;
use crate::run::say_history_is_incomplete;
use crate::tui::app::App;
use crate::tui::message::Stage;
use crate::tui::removal::{DoneItem, INDENT, Removal, ResultRow, ReviewRow};
use crate::tui::text;

const LEAST_ROOM_FOR_A_GROUP: usize = 24;

pub fn count_lines(app: &App, body: Rect) -> (usize, usize) {
    let Some(removal) = &app.removal else {
        return (0, 0);
    };
    let width = usize::from(body.width);
    let height = usize::from(body.height);
    match app.stage {
        Stage::Review => {
            let head = write_head_of_review(app, removal, width).len();
            (head + removal.review_rows.len(), height)
        }
        Stage::Result => {
            let head = write_head_of_result(app, removal, width).len();
            (head + removal.result_rows.len(), height)
        }
        _ => {
            let pinned = write_question(app, removal, width).len();
            let stakes = write_stakes(app, removal, width).len();
            (stakes, height.saturating_sub(pinned))
        }
    }
}

pub fn draw_review(app: &App, page: &mut Page, area: Rect) {
    let Some(removal) = &app.removal else {
        return;
    };
    let head = write_head_of_review(app, removal, area.width.into());
    let rows = &removal.review_rows;
    draw_scrolled(page, area, removal.first_row, head, rows, |row| {
        write_review_row(app, removal, *row, area)
    });
}

fn draw_scrolled<Row>(
    page: &mut Page,
    area: Rect,
    first_row: usize,
    head: Vec<Line<'static>>,
    rows: &[Row],
    write: impl Fn(&Row) -> Line<'static>,
) {
    let rows = rows.iter().skip(first_row.saturating_sub(head.len()));
    let lines = head.into_iter().skip(first_row).chain(rows.map(write));
    page.put_all(area, lines);
}

fn write_head_of_review(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let warnings = removal.warnings.iter();
    let warnings = warnings.flat_map(|line| wrap_with_mark(" ! ", line, width, palette.danger));
    let totals = removal.totals.iter();
    let totals = totals.flat_map(|line| wrap_styled(line, width, Style::new()));
    let blank = Line::raw("");
    let title = Line::styled(format!(" {}", text::GOES), palette.title);
    totals.chain(warnings).chain([blank, title]).collect()
}

fn write_review_row(app: &App, removal: &Removal, row: ReviewRow, area: Rect) -> Line<'static> {
    let findings = &removal.approved.findings;
    let items = &findings.plan.items;
    match row {
        ReviewRow::GoesAlong => {
            Line::styled(format!(" {}", text::GOES_ALONG), app.theme.palette.title)
        }
        ReviewRow::Title(position) => {
            let title = items.get(position).map_or("", |item| &item.group);
            write_title(app, findings, title, area.width.into())
                .patch_style(app.theme.palette.accent)
        }
        ReviewRow::Item(position) => items.get(position).map_or(Line::raw(""), |item| {
            let row = ItemRow {
                item,
                findings,
                mark: Some(Mark::Ticked),
                is_at_cursor: false,
                names_its_group: false,
            };
            row.write(app, area)
        }),
    }
}

pub fn draw_confirm(app: &App, page: &mut Page, area: Rect) {
    let Some(removal) = &app.removal else {
        return;
    };
    let width = usize::from(area.width);
    let pinned = write_question(app, removal, width);
    let lines_of_question = u16::try_from(pinned.len()).unwrap_or(u16::MAX);
    let lines_of_question = lines_of_question.min(area.height);
    let stakes = write_stakes(app, removal, width);
    let above = u16::try_from(stakes.len()).unwrap_or(u16::MAX);
    let above = Rect {
        height: above.min(area.height - lines_of_question),
        ..area
    };
    let below = Rect {
        y: area.y + above.height,
        height: lines_of_question,
        ..area
    };
    page.put_all(above, stakes.into_iter().skip(removal.first_row));
    page.put_all(below, pinned);
}

fn write_stakes(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let stakes = removal
        .question
        .split_last()
        .map_or(&[][..], |(_, rest)| rest);
    let danger = app.theme.palette.danger;
    let engines = &removal.approved.findings.engines;
    let names_a_local_engine = |line: &str| {
        let mut local = engines.iter().filter(|engine| engine.is_local);
        local.any(|engine| line.starts_with(&engine.describe()))
    };
    let write = |line: &String| {
        if names_a_local_engine(line) {
            wrap_styled(line, width, Style::new())
        } else {
            wrap_with_mark(" ! ", line, width, danger)
        }
    };
    stakes.iter().flat_map(write).collect()
}

fn write_question(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let question = removal.question.last().map_or("", String::as_str);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let keys = if removal.is_enter_enough() {
        text::PRESS_ENTER_OR_Y
    } else {
        text::PRESS_ONLY_Y
    };
    let mut lines = vec![Line::raw("")];
    lines.extend(wrap_styled(question, width, bold));
    lines.extend(wrap_styled(keys, width, app.theme.palette.accent));
    lines
}

pub fn draw_result(app: &App, page: &mut Page, area: Rect) {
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
    draw_scrolled(page, area, removal.first_row, head, rows, write);
}

fn write_head_of_result(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let mut lines = match &removal.outcome {
        None => Vec::new(),
        Some(Err(failure)) => {
            let message = failure.message.lines();
            let message =
                message.flat_map(|line| wrap_with_mark(" ! ", line, width, palette.danger));
            let end = wrap_styled(text::NOTHING_WAS_REMOVED, width, palette.title);
            message.chain(end).collect()
        }
        Some(Ok(report)) => {
            let described = describe_report(report);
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
    let (word, reason) = name_outcome(&done.result.outcome);
    let style = match done.result.outcome {
        Outcome::Removed | Outcome::Trashed => palette.success,
        Outcome::Skipped(_) => palette.size,
        Outcome::Failed(_) => palette.danger,
    };
    let findings = &removal.approved.findings;
    let item = done
        .position
        .and_then(|position| findings.plan.items.get(position));
    let label = clean_text(removal.find_label(&done.id).as_ref());
    let group = item.map_or("", |item| item.group.as_str());
    let engine = findings.find_only_engine();
    let group = engine.map_or(group, |engine| name_section(group, engine));
    let group = clean_text(group.as_ref());
    let freed = match reason {
        None => say_size(done.result.freed),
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
