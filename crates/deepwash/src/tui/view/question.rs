use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use super::page::{Page, wrap_styled, wrap_with_mark};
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
    let lines = stakes.iter();
    lines
        .flat_map(|line| wrap_with_mark(" ! ", line, width, danger))
        .collect()
}

fn write_question(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let question = removal.question.last().map_or("", String::as_str);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let keys = text::say_which_keys(removal.way_out, removal.is_enter_enough());
    let mut lines = vec![Line::raw("")];
    lines.extend(wrap_styled(question, width, bold));
    lines.extend(wrap_styled(&keys, width, app.theme.palette.accent));
    lines
}
