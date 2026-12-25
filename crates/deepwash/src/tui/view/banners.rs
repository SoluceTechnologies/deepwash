use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, cut_middle};
use super::history;
use crate::out::text::say_hidden;
use crate::out::words::say_count;
use crate::run::EngineSummary;
use crate::tui::app::{App, Overlay, OverlayKind};
use crate::tui::list::ToolList;
use crate::tui::message::{Screen, Stage};

const ENGINES_SHOWN_AT_MOST: usize = 3;

pub fn list_banners(app: &App, width: usize) -> Vec<Line<'static>> {
    if app.screen == Screen::History && app.overlay.is_none() {
        return history::list_banners(app, width);
    }
    if app.screen == Screen::Overview {
        return name_remote_engines(app, app.list_of(Tool::Docker), width);
    }
    let Some(list) = app.find_list() else {
        return Vec::new();
    };
    let is_help = matches!(
        app.overlay,
        Some(Overlay {
            kind: OverlayKind::Help,
            ..
        })
    );
    let is_named_in_the_question =
        app.stage == Stage::Confirm && list.findings.find_only_engine().is_none();
    let mut lines = if is_named_in_the_question {
        Vec::new()
    } else {
        name_engines(app, list, width)
    };
    if app.stage != Stage::List || is_help {
        return lines;
    }
    lines.extend(count_messages(app, list, width));
    let hidden = say_hidden(&list.findings);
    lines.extend(hidden.map(|hidden| {
        let hidden = cut_end(&hidden, width.saturating_sub(2), &app.theme.symbols);
        Line::styled(format!(" {hidden}"), app.theme.palette.accent)
    }));
    lines.extend(describe_filter(app, list, width));
    lines
}

pub fn name_engines(app: &App, list: &ToolList, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let engines = list.findings.engines.iter();
    let usable: Vec<&EngineSummary> = engines.filter(|engine| engine.problem.is_none()).collect();
    let write = |engine: &&EngineSummary| {
        let style = if engine.is_local {
            palette.faint
        } else {
            palette.danger
        };
        let name = cut_end(
            &engine.describe(),
            width.saturating_sub(2),
            &app.theme.symbols,
        );
        Line::styled(format!(" {name}"), style)
    };
    let mut lines: Vec<Line> = usable
        .iter()
        .take(ENGINES_SHOWN_AT_MOST)
        .map(write)
        .collect();
    if usable.len() > ENGINES_SHOWN_AT_MOST {
        let more = usable.len() - ENGINES_SHOWN_AT_MOST;
        lines.push(Line::styled(format!(" and {more} more"), palette.faint));
    }
    lines
}

pub fn list_messages(list: &ToolList) -> Vec<String> {
    let findings = &list.findings;
    let refused = findings.refused_choices.iter();
    let refused =
        refused.map(|refused| format!("'{}' is not ticked: {}", refused.id, refused.reason));
    let written = findings.warnings.iter().chain(&findings.plan.notes);
    let hidden = say_hidden(findings);
    let all = written.cloned().chain(refused).chain(hidden);
    all.map(|message| clean_text(message.as_ref())).collect()
}

fn count_messages(app: &App, list: &ToolList, width: usize) -> Option<Line<'static>> {
    let messages = list_messages(list);
    let first = messages.first()?;
    let count = say_count(messages.len(), "message");
    let start = format!(" ! {count}, m to read: ");
    let room = width.saturating_sub(start.len() + 1);
    Some(Line::from(vec![
        Span::styled(start, app.theme.palette.danger),
        Span::raw(cut_end(first, room, &app.theme.symbols)),
    ]))
}

fn describe_filter(app: &App, list: &ToolList, width: usize) -> Option<Line<'static>> {
    let view = &list.view;
    if view.filter.is_empty() && !view.is_typing_filter {
        return None;
    }
    let shown = view.iterate_positions().count();
    let all = list.findings.plan.items.len();
    let hidden = list.count_ticked_out_of_sight();
    let hidden = if hidden > 0 {
        format!(", {} hidden and still ticked", say_count(hidden, "item"))
    } else {
        String::new()
    };
    let end = format!("   {shown} of {all} shown{hidden}");
    let typed = if view.is_typing_filter { "_" } else { "" };
    let room = width.saturating_sub(end.len() + 5);
    let filter = cut_middle(&view.filter, room, &app.theme.symbols);
    Some(Line::from(vec![
        Span::styled(" / ", app.theme.palette.title),
        Span::raw(format!("{filter}{typed}")),
        Span::styled(end, app.theme.palette.accent),
    ]))
}

pub fn name_remote_engines(app: &App, list: &ToolList, width: usize) -> Vec<Line<'static>> {
    let mut engines = list.findings.engines.iter();
    if engines.all(|engine| engine.is_local) {
        return Vec::new();
    }
    name_engines(app, list, width)
}
