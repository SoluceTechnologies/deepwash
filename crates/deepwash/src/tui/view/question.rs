use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use super::page::{Page, wrap_styled, wrap_with_mark};
use super::review::write_what_was_left;
use crate::tui::app::App;
use crate::tui::removal::Removal;
use crate::tui::text;

pub fn count_lines(app: &App, removal: &Removal, body: Rect) -> (usize, usize) {
    let width = usize::from(body.width);
    let pinned = write_question(app, removal, width).len();
    let stakes = write_stakes(app, removal, width).len();
    (stakes, usize::from(body.height).saturating_sub(pinned))
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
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
    let findings = &removal.approved.findings;
    let named_above = findings.find_only_engine();
    let named_above = named_above.map(|engine| format!("{}: ", engine.describe()));
    let names_a_local_engine = |line: &str| {
        let mut local = findings.engines.iter().filter(|engine| engine.is_local);
        local.any(|engine| line.starts_with(&engine.describe()))
    };
    let write = |line: &String| {
        let counts = named_above
            .as_ref()
            .and_then(|name| line.strip_prefix(name));
        if let Some(counts) = counts {
            wrap_styled(counts, width, Style::new())
        } else if names_a_local_engine(line) {
            wrap_styled(line, width, Style::new())
        } else {
            wrap_with_mark(" ! ", line, width, danger)
        }
    };
    let left = write_what_was_left(app, removal, width).into_iter();
    left.chain(stakes.iter().flat_map(write)).collect()
}

fn write_question(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let question = removal.question.last().map_or("", String::as_str);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let keys = if removal.is_enter_enough() {
        removal.approved.findings.wording.say_which_key_starts()
    } else {
        text::PRESS_ONLY_Y
    };
    let mut lines = vec![Line::raw("")];
    lines.extend(wrap_styled(question, width, bold));
    lines.extend(wrap_styled(keys, width, app.theme.palette.accent));
    lines
}
