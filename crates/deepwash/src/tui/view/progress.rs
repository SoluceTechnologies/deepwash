use std::iter;

use deepwash_core::model::Tool;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::cut_end;
use super::page::{Page, wrap_styled, wrap_with_mark};
use super::result::write_done;
use crate::run::{PATIENCE, PROTECTED_FOLDERS_AWAITED, say_what_is_awaited, say_what_still_runs};
use crate::tui::app::App;
use crate::tui::removal::Removal;
use crate::tui::text;

const WIDTH_OF_THE_GAUGE: usize = 24;

pub fn count_lines(app: &App, body: Rect) -> (usize, usize) {
    let Some(removal) = &app.removal else {
        return (0, 0);
    };
    let head = write_head(app, removal, body.width.into()).len();
    let room = usize::from(body.height).saturating_sub(head + 1);
    (removal.done.len(), room)
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(removal) = &app.removal else {
        return;
    };
    let width = usize::from(area.width);
    let head = write_head(app, removal, width);
    let count = u16::try_from(head.len())
        .unwrap_or(u16::MAX)
        .min(area.height);
    page.put_all(area, head);
    let below = Rect {
        y: area.y + count,
        height: area.height - count,
        ..area
    };
    let latest_first = removal.done.iter().rev().skip(removal.first_row);
    let rows = latest_first.map(|done| write_done(app, removal, done, width));
    page.put_all(below, iter::once(Line::raw("")).chain(rows));
}

fn write_head(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let mut lines = vec![write_gauge(app, removal)];
    lines.push(name_what_is_being_removed(app, removal, width));
    let stopping = removal.approved.findings.wording.say_that_it_stops();
    if removal.is_stopping {
        lines.extend(wrap_with_mark(" ! ", stopping, width, palette.danger));
    }
    let waited = app.now.saturating_sub(removal.last_event_at);
    if waited >= PATIENCE
        && let Some(awaited) = say_what_takes_long(removal)
    {
        lines.extend(wrap_styled(&awaited, width, palette.accent));
    }
    lines
}

fn say_what_takes_long(removal: &Removal) -> Option<String> {
    if !removal.is_gate_open {
        return Some(PROTECTED_FOLDERS_AWAITED.into());
    }
    let at_work = removal.at_work.first();
    let label = at_work.map(|id| removal.find_label(id));
    if at_work.is_some_and(|id| removal.is_command(id)) {
        return label.map(say_what_still_runs);
    }
    let is_about_an_engine = removal.approved.tool == Tool::Docker;
    is_about_an_engine.then(|| format!("{} {}", say_what_is_awaited(label), text::LONGEST_WAITS))
}

fn write_gauge(app: &App, removal: &Removal) -> Line<'static> {
    let palette = &app.theme.palette;
    let symbols = &app.theme.symbols;
    let done = removal.done.len();
    let full = WIDTH_OF_THE_GAUGE * done.min(removal.count) / removal.count.max(1);
    let seconds = app.now.saturating_sub(removal.started_at).as_secs();
    let mut gauge = vec![
        Span::styled(format!(" {}", symbols.full.repeat(full)), palette.accent),
        Span::styled(
            symbols.empty.repeat(WIDTH_OF_THE_GAUGE - full),
            palette.faint,
        ),
        Span::raw(format!(" {done} of {} done, ", removal.count)),
    ];
    if removal.approved.findings.wording.is_about_tasks() {
        gauge.push(Span::raw(format!("{seconds} s")));
    } else {
        gauge.push(Span::styled(
            symbols.write_size(removal.freed),
            palette.size,
        ));
        gauge.push(Span::raw(format!(" freed, {seconds} s")));
    }
    Line::from(gauge)
}

fn name_what_is_being_removed(app: &App, removal: &Removal, width: usize) -> Line<'static> {
    let labels = removal.at_work.iter().map(|id| removal.find_label(id));
    let labels: Vec<String> = labels.map(|label| app.write_label(label)).collect();
    let wording = removal.approved.findings.wording;
    let now = if labels.is_empty() {
        text::CHECKING.to_string()
    } else {
        format!("{} {}", wording.say_what_is_at_work(), labels.join(", "))
    };
    let room = width.saturating_sub(15);
    Line::from(vec![
        Span::styled(
            format!(" {} ", app.choose_frame_of_spinner()),
            app.theme.palette.title,
        ),
        Span::raw(cut_end(&now, room, &app.theme.symbols)),
    ])
}
