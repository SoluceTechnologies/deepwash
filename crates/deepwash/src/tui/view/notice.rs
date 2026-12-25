use ratatui::text::Line;

use super::page::{keep_first_lines, wrap_with_mark};
use crate::tui::app::App;

const LINES_AT_MOST: usize = 6;

pub fn wrap_notice(app: &App, width: usize, most: usize) -> Vec<Line<'static>> {
    let Some(notice) = &app.notice else {
        return Vec::new();
    };
    let palette = &app.theme.palette;
    let (mark, style) = if notice.is_problem {
        (" ! ", palette.danger)
    } else {
        (" ", palette.accent)
    };
    let lines = wrap_with_mark(mark, &notice.text, width, style);
    let end = Line::styled(format!(" {}", app.theme.symbols.ellipsis), style);
    keep_first_lines(lines, most.min(LINES_AT_MOST), end)
}
