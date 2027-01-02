use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::measure;
use super::page::Page;
use crate::tui::app::{App, Focus};
use crate::tui::message::Screen;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let palette = &app.theme.palette;
    let names = Screen::ALL.map(Screen::name);
    let is_open = |screen: &Screen| app.screen == *screen;
    let open = Screen::ALL.iter().position(is_open).unwrap_or_default();
    let start = format!(" {} ", app.theme.symbols.wave);
    let (start, entries) = lay_out_menu(&start, &names, open, area.width.into());
    let mut spans = vec![Span::styled(start, palette.title)];
    let entries = entries.into_iter().zip(Screen::ALL);
    spans.extend(entries.map(|(entry, screen)| {
        let style = if app.focus == Focus::Sidebar && app.pointed == screen {
            palette.cursor
        } else if app.screen == screen {
            palette.title
        } else {
            palette.faint
        };
        Span::styled(entry, style)
    }));
    page.put(area, 0, &Line::from(spans));
}

pub fn lay_out_menu(
    start: &str,
    names: &[&str],
    open: usize,
    room: usize,
) -> (String, Vec<String>) {
    let write = |before_the_open_one: &str, write_other: fn(usize, &str) -> String| {
        let names = names.iter().enumerate();
        let entries = names.map(|(index, name)| {
            let number = index + 1;
            if index == open {
                format!("{before_the_open_one}[{number} {name}]")
            } else {
                write_other(number, name)
            }
        });
        entries.collect::<Vec<String>>()
    };
    let wide = (
        start.to_string(),
        write("", |number, name| format!(" {number} {name} ")),
    );
    let close = (
        String::new(),
        write(" ", |number, name| format!(" {number} {name}")),
    );
    let fits = |(start, entries): &(String, Vec<String>)| {
        let entries = entries.iter().map(|entry| measure(entry));
        measure(start) + entries.sum::<usize>() <= room
    };
    let numbers = || {
        (
            start.to_string(),
            write("", |number, _| format!(" {number} ")),
        )
    };
    [wide, close].into_iter().find(fits).unwrap_or_else(numbers)
}
