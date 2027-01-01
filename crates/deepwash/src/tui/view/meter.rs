use ratatui::text::Span;

use crate::tui::theme::Theme;

pub fn draw_meter(share: Option<f64>, width: usize, theme: &Theme) -> [Span<'static>; 2] {
    let Some(share) = share else {
        return [Span::raw(" ".repeat(width)), Span::raw("")];
    };
    let full = (share.clamp(0.0, 1.0) * width as f64).round() as usize;
    let (symbols, palette) = (&theme.symbols, &theme.palette);
    [
        Span::styled(symbols.full.repeat(full), palette.accent),
        Span::styled(symbols.empty.repeat(width - full), palette.faint),
    ]
}
