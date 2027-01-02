mod head;
mod notes;
mod row;

use deepwash_core::model::Tool;
use ratatui::layout::Rect;
use ratatui::text::Line;

use super::page::{Page, wrap_styled};
use crate::tui::app::App;
use crate::tui::text;

const HEIGHT_WITH_SPACES: usize = 14;

type LineOfATool = (Option<Tool>, Line<'static>);

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let lines = lay_out(app, area).into_iter();
    page.put_all(area, lines.map(|(_, line)| line));
}

pub fn find_tool_at(app: &App, area: Rect, line: u16) -> Option<Tool> {
    let lines = lay_out(app, area);
    let (tool, _) = lines.get(usize::from(line.checked_sub(area.y)?))?;
    *tool
}

fn lay_out(app: &App, area: Rect) -> Vec<LineOfATool> {
    let (width, height) = (usize::from(area.width), usize::from(area.height));
    let space = usize::from(height >= HEIGHT_WITH_SPACES);
    let blank = || (0..space).map(|_| (None, Line::raw("")));
    let room_above = height.saturating_sub(Tool::IN_THE_OVERVIEW.len());
    let (above, title) = head::write_head(app, width, room_above);
    let mut lines: Vec<LineOfATool> = above.into_iter().map(|line| (None, line)).collect();
    lines.extend(blank());
    lines.extend(title.map(|title| (None, title)));
    let tools = Tool::IN_THE_OVERVIEW.iter();
    lines.extend(tools.map(|tool| (Some(*tool), row::write_row(app, *tool, width))));

    let mut left = height.saturating_sub(lines.len());
    let end = explain_ticks(app, width, space > 0);
    let end = if end.len() <= left { end } else { Vec::new() };
    left -= end.len();
    let notes = notes::write_notes(app, width, left.saturating_sub(2 * space));
    lines.extend(blank());
    lines.extend(notes);
    lines.extend(blank());
    lines.extend(end.into_iter().map(|line| (None, line)));
    lines
}

fn explain_ticks(app: &App, width: usize, has_room: bool) -> Vec<Line<'static>> {
    let second = has_room.then_some(text::WHERE_TO_CHANGE_TICKS);
    let sentences = [text::NOTHING_GOES_UNCONFIRMED].into_iter().chain(second);
    let faint = app.theme.palette.faint;
    sentences
        .flat_map(|sentence| wrap_styled(sentence, width, faint))
        .collect()
}
