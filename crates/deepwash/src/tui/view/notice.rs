use ratatui::text::Line;

use super::page::wrap_with_mark;
use crate::tui::app::App;

const LINES_AT_MOST: usize = 6;

pub fn wrap_notice(app: &App, width: usize) -> Vec<Line<'static>> {
    let Some(notice) = &app.notice else {
        return Vec::new();
    };
    let palette = &app.theme.palette;
    let (mark, style) = if notice.is_problem {
        (" ! ", palette.danger)
    } else {
        (" ", palette.accent)
    };
    let mut lines = wrap_with_mark(mark, &notice.text, width, style);
    if lines.len() > LINES_AT_MOST {
        lines.truncate(LINES_AT_MOST - 1);
        lines.push(Line::styled(
            format!(" {}", app.theme.symbols.ellipsis),
            style,
        ));
    }
    lines
}
