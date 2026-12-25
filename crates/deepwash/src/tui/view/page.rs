use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, measure, wrap};
use crate::tui::theme::Theme;

pub struct Page<'draw> {
    pub buffer: &'draw mut Buffer,
    pub theme: &'draw Theme,
}

impl Page<'_> {
    pub fn put(&mut self, area: Rect, line: usize, content: &Line) {
        let Ok(line) = u16::try_from(line) else {
            return;
        };
        if line < area.height {
            self.buffer
                .set_line(area.x, area.y + line, content, area.width);
        }
    }

    pub fn put_all<'line>(&mut self, area: Rect, lines: impl IntoIterator<Item = Line<'line>>) {
        for (index, line) in lines.into_iter().take(area.height.into()).enumerate() {
            self.put(area, index, &line);
        }
    }

    pub fn put_scrolled<Row>(
        &mut self,
        area: Rect,
        first_row: usize,
        head: Vec<Line<'static>>,
        rows: &[Row],
        write: impl Fn(&Row) -> Line<'static>,
    ) {
        let rows = rows.iter().skip(first_row.saturating_sub(head.len()));
        let lines = head.into_iter().skip(first_row).chain(rows.map(write));
        self.put_all(area, lines);
    }

    pub fn cover(&mut self, area: Rect) {
        for position in area.positions() {
            if let Some(cell) = self.buffer.cell_mut(position) {
                cell.reset();
            }
        }
    }

    pub fn put_right(&mut self, area: Rect, line: usize, content: &Line) {
        let width = u16::try_from(content.width()).unwrap_or(u16::MAX);
        let room = area.width.saturating_sub(1);
        if width <= room {
            let right = Rect {
                x: area.x + room - width,
                width,
                ..area
            };
            self.put(right, line, content);
        }
    }

    pub fn put_rule(&mut self, area: Rect, line: usize) {
        let rule = self.theme.symbols.horizontal.repeat(area.width.into());
        self.put(area, line, &Line::styled(rule, self.theme.palette.accent));
    }

    pub fn put_titled_rule(&mut self, area: Rect, line: usize, title: &str) {
        self.put_rule(area, line);
        let width = usize::from(area.width).saturating_sub(4);
        let title = cut_end(title, width, &self.theme.symbols);
        let inside = Rect {
            x: area.x + area.width.min(1),
            width: area.width.saturating_sub(1),
            ..area
        };
        let title = Line::styled(format!(" {title} "), self.theme.palette.title);
        self.put(inside, line, &title);
    }
}

pub fn keep_first_lines(
    mut lines: Vec<Line<'static>>,
    most: usize,
    end: Line<'static>,
) -> Vec<Line<'static>> {
    if lines.len() <= most {
        return lines;
    }
    lines.truncate(most);
    if let Some(last) = lines.last_mut() {
        *last = end;
    }
    lines
}

pub fn wrap_styled(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    wrap_with_mark(" ", text, width, style)
}

pub fn wrap_with_mark(mark: &str, text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    let indent = measure(mark);
    let lines = wrap(text, width.saturating_sub(indent + 1));
    let lines = lines.into_iter().enumerate();
    lines
        .map(|(index, line)| {
            let start = if index == 0 {
                mark.to_string()
            } else {
                " ".repeat(indent)
            };
            Line::from(vec![Span::styled(start, style), Span::styled(line, style)])
        })
        .collect()
}
