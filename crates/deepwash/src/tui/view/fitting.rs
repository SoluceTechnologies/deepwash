use ratatui::style::Style;
use ratatui::text::Span;

use crate::tui::theme::Symbols;

pub fn measure(text: &str) -> usize {
    Span::raw(text).width()
}

pub fn cut_end(text: &str, width: usize, symbols: &Symbols) -> String {
    cut(text, width, symbols, false)
}

pub fn cut_middle(text: &str, width: usize, symbols: &Symbols) -> String {
    cut(text, width, symbols, true)
}

fn cut(text: &str, width: usize, symbols: &Symbols, keeps_the_end: bool) -> String {
    let pieces = split(text);
    if pieces.iter().map(|(_, width)| width).sum::<usize>() <= width {
        return pieces.into_iter().map(|(piece, _)| piece).collect();
    }
    let ellipsis = symbols.ellipsis;
    let Some(room) = width.checked_sub(measure(ellipsis)) else {
        return ".".repeat(width);
    };
    let room_at_the_end = if keeps_the_end { room / 2 } else { 0 };
    let start = take_width(pieces.iter(), room - room_at_the_end);
    let mut end = take_width(pieces.iter().rev(), room_at_the_end);
    end.reverse();
    format!("{}{ellipsis}{}", start.concat(), end.concat())
}

pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut line_width = 0;
    let mut last_space: Option<usize> = None;
    for (piece, piece_width) in split(text) {
        if line_width + piece_width > width && !line.is_empty() {
            let rest = match last_space.take() {
                Some(space) => line.split_off(space + 1),
                None => String::new(),
            };
            lines.push(line.trim_end().to_string());
            line_width = measure(&rest);
            line = rest;
        }
        if piece == " " {
            if line.is_empty() && !lines.is_empty() {
                continue;
            }
            last_space = Some(line.len());
        }
        line.push_str(&piece);
        line_width += piece_width;
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

fn split(text: &str) -> Vec<(String, usize)> {
    let span = Span::raw(text);
    let graphemes = span.styled_graphemes(Style::default());
    graphemes
        .map(|grapheme| (grapheme.symbol.to_string(), measure(grapheme.symbol)))
        .collect()
}

fn take_width<'text>(
    pieces: impl Iterator<Item = &'text (String, usize)>,
    room: usize,
) -> Vec<&'text str> {
    let mut used = 0;
    let fits = |(_, width): &&(String, usize)| {
        used += width;
        used <= room
    };
    let taken = pieces.take_while(fits);
    taken.map(|(piece, _)| piece.as_str()).collect()
}
