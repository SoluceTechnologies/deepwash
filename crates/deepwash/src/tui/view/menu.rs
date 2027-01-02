use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::measure;
use super::page::Page;
use crate::tui::app::{App, Focus};
use crate::tui::message::Screen;

const LEAST_HEIGHT_FOR_TWO_LINES: u16 = 20;
const MOST_LINES: usize = 2;

pub fn write_menu(app: &App) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let names = Screen::ALL.map(Screen::name);
    let is_open = |screen: &Screen| app.screen == *screen;
    let open = Screen::ALL.iter().position(is_open).unwrap_or_default();
    let start = format!(" {} ", app.theme.symbols.wave);
    let (width, height) = app.size;
    let room = usize::from(width);
    let may_wrap = height >= LEAST_HEIGHT_FOR_TWO_LINES;
    let in_lines = may_wrap.then(|| wrap_menu(&names, open, room)).flatten();
    let lines = in_lines.unwrap_or_else(|| vec![lay_out_menu(&start, &names, open, room)]);
    let mut screens = Screen::ALL.into_iter();
    let lines = lines.into_iter().map(|(start, entries)| {
        let mut spans = vec![Span::styled(start, palette.title)];
        spans.extend(
            entries
                .into_iter()
                .zip(&mut screens)
                .map(|(entry, screen)| {
                    let style = if app.focus == Focus::Sidebar && app.pointed == screen {
                        palette.cursor
                    } else if app.screen == screen {
                        palette.title
                    } else {
                        palette.faint
                    };
                    Span::styled(entry, style)
                }),
        );
        Line::from(spans)
    });
    lines.collect()
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    page.put_all(area, write_menu(app));
}

type MenuLine = (String, Vec<String>);

fn wrap_menu(names: &[&str], open: usize, room: usize) -> Option<Vec<MenuLine>> {
    let (_, entries) = write_close(names, open);
    let mut lines: Vec<MenuLine> = vec![MenuLine::default()];
    let mut used = 0;
    for entry in entries {
        let width = measure(&entry);
        if used + width > room {
            lines.push(MenuLine::default());
            used = 0;
        }
        used += width;
        lines.last_mut()?.1.push(entry);
    }
    (lines.len() == MOST_LINES).then_some(lines)
}

fn write_close(names: &[&str], open: usize) -> MenuLine {
    let entries = write_entries(names, open, " ", |number, name| format!(" {number} {name}"));
    (String::new(), entries)
}

fn write_entries(
    names: &[&str],
    open: usize,
    before_the_open_one: &str,
    write_other: fn(usize, &str) -> String,
) -> Vec<String> {
    let names = names.iter().enumerate();
    let entries = names.map(|(index, name)| {
        let number = Screen::number_at(index);
        if index == open {
            format!("{before_the_open_one}[{number} {name}]")
        } else {
            write_other(number, name)
        }
    });
    entries.collect()
}

pub fn lay_out_menu(start: &str, names: &[&str], open: usize, room: usize) -> MenuLine {
    let wide = (
        start.to_string(),
        write_entries(names, open, "", |number, name| format!(" {number} {name} ")),
    );
    let fits = |(start, entries): &MenuLine| {
        let entries = entries.iter().map(|entry| measure(entry));
        measure(start) + entries.sum::<usize>() <= room
    };
    let numbers = || {
        (
            start.to_string(),
            write_entries(names, open, "", |number, _| format!(" {number} ")),
        )
    };
    [wide, write_close(names, open)]
        .into_iter()
        .find(fits)
        .unwrap_or_else(numbers)
}
