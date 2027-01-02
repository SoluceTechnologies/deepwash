use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::LineOfATool;
use crate::out::words::{describe_tool, name_tool};
use crate::run::WHEN_THE_TRASH_FREES;
use crate::tui::app::App;
use crate::tui::list::Phase;
use crate::tui::text;
use crate::tui::view::banners::{MARK, count_messages, needs_attention};
use crate::tui::view::fitting::{cut_end, measure};
use crate::tui::view::page::{keep_first_lines, wrap_styled, wrap_with_mark};

const LEAST_LINES_OF_A_PROBLEM: usize = 2;
const MOST_LINES_OF_A_PROBLEM: usize = 6;

struct Note {
    place: usize,
    tool: Tool,
    lines: Vec<Line<'static>>,
}

pub fn write_notes(app: &App, width: usize, mut room: usize) -> Vec<LineOfATool> {
    let mut notes = list_notes_by_weight(app, width, room);
    notes.retain(|note| {
        let fits = note.lines.len() <= room;
        if fits {
            room -= note.lines.len();
        }
        fits
    });
    notes.sort_by_key(|note| note.place);
    let lines = notes.into_iter().flat_map(|note| {
        let tool = note.tool;
        note.lines.into_iter().map(move |line| (Some(tool), line))
    });
    lines.collect()
}

fn list_notes_by_weight(app: &App, width: usize, room: usize) -> Vec<Note> {
    let pointed = app.overview.pointed;
    let about = Note {
        place: 0,
        tool: pointed,
        lines: vec![write_about(app, pointed)],
    };
    let most = room.saturating_sub(about.lines.len());
    let most = most.clamp(LEAST_LINES_OF_A_PROBLEM, MOST_LINES_OF_A_PROBLEM);
    let tools = Tool::IN_THE_OVERVIEW.iter().enumerate();
    let matters = tools.map(|(index, tool)| Note {
        place: index + 1,
        tool: *tool,
        lines: tell_what_matters(app, *tool, width, most),
    });
    let (of_the_pointed, others): (Vec<Note>, Vec<Note>) =
        matters.partition(|note| note.tool == pointed);
    let trash = Tool::IN_THE_OVERVIEW.iter().copied();
    let trash = trash.filter(|tool| {
        let list = app.list_of(*tool);
        list.is_ready() && list.could_be_freed.goes_to_the_trash
    });
    let trash = trash.take(1).map(|tool| Note {
        place: Tool::IN_THE_OVERVIEW.len() + 1,
        tool,
        lines: wrap_styled(WHEN_THE_TRASH_FREES, width, app.theme.palette.faint),
    });
    let notes = of_the_pointed.into_iter().chain([about]).chain(others);
    notes.chain(trash).collect()
}

fn write_about(app: &App, tool: Tool) -> Line<'static> {
    let about = format!(" {}: {}", name_tool(tool), describe_tool(tool));
    Line::styled(about, app.theme.palette.faint)
}

fn tell_what_matters(app: &App, tool: Tool, width: usize, most: usize) -> Vec<Line<'static>> {
    let list = app.list_of(tool);
    let name = name_tool(tool);
    match &list.phase {
        Phase::Failed(failure) => {
            let message = failure.message.lines().collect::<Vec<_>>().join(" ");
            let message = clean_text(message.as_ref());
            let message = format!("{name}: {message}");
            let lines = wrap_with_mark(MARK, &message, width, Style::new());
            let ellipsis = app.theme.symbols.ellipsis;
            let indent = " ".repeat(MARK.len());
            let end = format!("{indent}{ellipsis} {}", text::ENTER_READS_ALL);
            keep_first_lines(lines, most, Line::styled(end, app.theme.palette.faint))
        }
        Phase::Scanning {
            awaited: Some(awaited),
            ..
        } => {
            let awaited = format!(" {name}: {}", clean_text(awaited.as_ref()));
            let awaited = cut_end(&awaited, width.saturating_sub(1), &app.theme.symbols);
            vec![Line::styled(awaited, app.theme.palette.faint)]
        }
        Phase::Ready => {
            let room = width.saturating_sub(measure(name) + 2);
            let messages = count_messages(app, list, room);
            let named = messages.map(|mut messages| {
                let mark = if needs_attention(list) { MARK } else { " " };
                let name = format!("{mark}{name}:");
                let count = messages.spans.first().map(|first| {
                    let content = first.content.replacen(mark, " ", 1);
                    Span::styled(format!("{name}{content}"), first.style)
                });
                messages.spans.splice(..1, count);
                messages
            });
            named.into_iter().collect()
        }
        Phase::NotStarted | Phase::Scanning { awaited: None, .. } => Vec::new(),
    }
}
