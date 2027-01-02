use ratatui::text::Span;

use crate::tui::app::App;

pub fn count_cells(part: u64, whole: u64, width: usize) -> usize {
    let all = u128::try_from(width).unwrap_or_default();
    let cells = all * u128::from(part.min(whole)) / u128::from(whole.max(1));
    usize::try_from(cells).unwrap_or(width)
}

pub fn write_gauge(app: &App, full: usize, width: usize) -> [Span<'static>; 2] {
    let (palette, symbols) = (&app.theme.palette, &app.theme.symbols);
    let empty = width.saturating_sub(full);
    [
        Span::styled(symbols.full.repeat(full), palette.accent),
        Span::styled(symbols.empty.repeat(empty), palette.faint),
    ]
}
