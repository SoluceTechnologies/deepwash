use deepwash_core::model::Tool;
use ratatui::text::{Line, Span};

use super::banners::list_messages;
use super::dashboard::describe_state;
use super::details::describe_item_at_cursor;
use super::explorer_details::describe_entry_at_cursor;
use super::page::{wrap_styled, wrap_with_mark};
use crate::out::words::name_tool;
use crate::tui::app::{App, OverlayKind};
use crate::tui::message::Screen;
use crate::tui::text;

const WIDTH_OF_THE_KEYS: usize = 21;

pub fn list_overlay_lines(app: &App, kind: OverlayKind, width: usize) -> Vec<Line<'static>> {
    match kind {
        OverlayKind::Details if app.screen == Screen::Status => describe_state(app, width),
        OverlayKind::Details if app.screen == Screen::Analyze => {
            describe_entry_at_cursor(app, width)
        }
        OverlayKind::Details => describe_item_at_cursor(app, width, true),
        OverlayKind::Messages => {
            let messages = match app.find_list() {
                Some(list) => list_messages(list),
                None => list_messages_of_every_tool(app),
            };
            if messages.is_empty() {
                return wrap_styled(text::NO_MESSAGES, width, app.theme.palette.faint);
            }
            let plain = ratatui::style::Style::new();
            let lines = messages.iter();
            lines
                .flat_map(|message| wrap_with_mark(" - ", message, width, plain))
                .collect()
        }
        OverlayKind::Help => write_help(app, width),
    }
}

fn list_messages_of_every_tool(app: &App) -> Vec<String> {
    let lists = Tool::IN_THE_OVERVIEW.iter().map(|tool| app.list_of(*tool));
    let messages = lists.flat_map(|list| {
        let messages = list_messages(list).into_iter();
        messages.map(|message| format!("{}: {message}", name_tool(list.tool)))
    });
    messages.collect()
}

fn write_help(app: &App, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let symbols = &app.theme.symbols;
    let mut lines = Vec::new();
    for (section, entries) in text::list_help(symbols, app.screen) {
        lines.push(Line::styled(format!(" {section}"), palette.title));
        for (key, meaning) in entries {
            let room = width.saturating_sub(WIDTH_OF_THE_KEYS + 1);
            let wrapped = super::fitting::wrap(&meaning, room);
            for (index, part) in wrapped.into_iter().enumerate() {
                let key = if index == 0 { key.as_str() } else { "" };
                lines.push(Line::from(vec![
                    Span::styled(format!("   {key:<18}"), palette.accent),
                    Span::raw(part),
                ]));
            }
        }
        lines.push(Line::raw(""));
    }
    lines
}
