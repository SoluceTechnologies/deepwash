use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::measure;
use super::page::Page;
use crate::tui::app::{App, Focus};
use crate::tui::message::Screen;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let palette = &app.theme.palette;
    let start = format!(" {} ", app.theme.symbols.wave);
    let room = usize::from(area.width).saturating_sub(measure(&start));
    let names = Screen::ALL.map(Screen::name);
    let is_open = |screen: &Screen| app.screen == *screen;
    let open = Screen::ALL.iter().position(is_open).unwrap_or_default();
    let entries = lay_out_menu(&names, open, room).into_iter();
    let mut spans = vec![Span::styled(start, palette.title)];
    spans.extend(entries.zip(Screen::ALL).map(|(entry, screen)| {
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

pub fn lay_out_menu(names: &[&str], open: usize, room: usize) -> Vec<String> {
    let write = |shows_every_name: bool| -> Vec<String> {
        let names = names.iter().enumerate();
        let entries = names.map(|(index, name)| {
            let number = index + 1;
            match (index == open, shows_every_name) {
                (true, _) => format!("[{number} {name}]"),
                (false, true) => format!(" {number} {name} "),
                (false, false) => format!(" {number} "),
            }
        });
        entries.collect()
    };
    let every_name = write(true);
    let width: usize = every_name.iter().map(|entry| measure(entry)).sum();
    if width <= room {
        every_name
    } else {
        write(false)
    }
}
