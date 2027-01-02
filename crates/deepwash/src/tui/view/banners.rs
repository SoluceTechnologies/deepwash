use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, cut_middle, wrap};
use super::page::keep_first_lines;
use super::{dashboard, explorer, history};
use crate::out::text::say_hidden;
use crate::out::words::say_count;
use crate::run::{EngineSummary, Findings};
use crate::tui::app::{App, Overlay, OverlayKind};
use crate::tui::list::ToolList;
use crate::tui::message::{Screen, Stage};

pub const MARK: &str = " ! ";
const ENGINES_SHOWN_AT_MOST: usize = 3;

pub fn list_banners(app: &App, width: usize, most: usize) -> Vec<Line<'static>> {
    if app.screen == Screen::History && app.overlay.is_none() {
        let end = Line::raw(format!(" {}", app.theme.symbols.ellipsis));
        return keep_first_lines(history::list_banners(app, width), most, end);
    }
    if app.screen == Screen::Overview {
        return name_remote_engines(app, &app.list_of(Tool::Docker).findings, width, most);
    }
    if app.screen == Screen::Status {
        let is_shown = app.overlay.is_none() && most > 0;
        let banners = is_shown.then(|| dashboard::list_banners(app, width));
        return banners.unwrap_or_default();
    }
    let is_help = matches!(
        app.overlay,
        Some(Overlay {
            kind: OverlayKind::Help,
            ..
        })
    );
    if app.stage != Stage::List {
        let findings = app.find_shown_findings();
        let findings = findings.filter(|findings| {
            app.stage != Stage::Confirm || findings.find_only_engine().is_some()
        });
        return findings.map_or(Vec::new(), |findings| {
            name_engines(app, findings, width, most)
        });
    }
    if app.screen == Screen::Analyze && app.overlay.is_none() {
        let end = Line::raw(format!(" {}", app.theme.symbols.ellipsis));
        return keep_first_lines(explorer::list_banners(app, width), most, end);
    }
    let Some(list) = app.find_list() else {
        return Vec::new();
    };
    if is_help {
        return name_engines(app, &list.findings, width, most);
    }
    let messages = count_messages(app, list, width);
    let filter = describe_filter(app, list, width);
    let hidden = say_hidden(&list.findings);
    let awaited = list.find_awaited().filter(|_| !list.view.rows.is_empty());
    let others = [
        messages.is_some(),
        filter.is_some(),
        hidden.is_some(),
        awaited.is_some(),
    ];
    let others = others.into_iter().filter(|is_there| *is_there).count();
    let mut lines = name_engines(app, &list.findings, width, most.saturating_sub(others));
    let room = 1 + most.saturating_sub(others + lines.len());
    lines.extend(messages);
    let shares = 1 + usize::from(hidden.is_some() && awaited.is_some());
    let sentences = [hidden, awaited.map(|awaited| clean_text(awaited.as_ref()))];
    for sentence in sentences.iter().flatten() {
        lines.extend(wrap_within(app, sentence, width, room / shares));
    }
    lines.extend(filter);
    lines
}

fn wrap_within(app: &App, sentence: &str, width: usize, most: usize) -> Vec<Line<'static>> {
    let symbols = &app.theme.symbols;
    let sentences = wrap(sentence, width.saturating_sub(2));
    let (whole, rest) = sentences.split_at(sentences.len().min(most.saturating_sub(1)));
    let rest = cut_end(&rest.join(" "), width.saturating_sub(2), symbols);
    let lines = whole.iter().cloned().chain([rest]);
    lines
        .filter(|line| !line.is_empty())
        .map(|line| Line::styled(format!(" {line}"), app.theme.palette.accent))
        .collect()
}

pub fn name_engines(
    app: &App,
    findings: &Findings,
    width: usize,
    most: usize,
) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let engines = findings.engines.iter();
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
    let most_named = ENGINES_SHOWN_AT_MOST.min(most);
    let named = if usable.len() <= most_named {
        usable.len()
    } else {
        most.saturating_sub(1).clamp(1, ENGINES_SHOWN_AT_MOST)
    };
    let mut lines: Vec<Line> = usable.iter().take(named).map(write).collect();
    if usable.len() > named {
        let more = usable.len() - named;
        lines.push(Line::styled(format!(" and {more} more"), palette.faint));
    }
    lines
}

pub fn list_messages(list: &ToolList) -> Vec<String> {
    let findings = &list.findings;
    let refused = findings.refused_choices.iter();
    let refused = refused.map(|refused| {
        let id = list.view.home.shorten(&refused.id);
        format!("'{id}' is not selected: {}", refused.reason)
    });
    let written = findings.warnings.iter().chain(&findings.plan.notes);
    let all = written.cloned().chain(refused);
    all.map(|message| clean_text(message.as_ref())).collect()
}

pub fn needs_attention(list: &ToolList) -> bool {
    let findings = &list.findings;
    !findings.warnings.is_empty() || !findings.refused_choices.is_empty()
}

pub fn count_messages(app: &App, list: &ToolList, width: usize) -> Option<Line<'static>> {
    let messages = list_messages(list);
    let first = messages.first()?;
    let count = say_count(messages.len(), "message");
    let (mark, style) = if needs_attention(list) {
        (MARK, app.theme.palette.danger)
    } else {
        (" ", app.theme.palette.faint)
    };
    let start = format!("{mark}{count}, m to read: ");
    let room = width.saturating_sub(start.len() + 1);
    Some(Line::from(vec![
        Span::styled(start, style),
        Span::raw(cut_end(first, room, &app.theme.symbols)),
    ]))
}

fn describe_filter(app: &App, list: &ToolList, width: usize) -> Option<Line<'static>> {
    let view = &list.view;
    if view.filter.is_empty() && !view.is_typing_filter {
        return None;
    }
    let filter = Filter {
        text: &view.filter,
        is_typing: view.is_typing_filter,
        shown: view.iterate_positions().count(),
        all: list.findings.plan.items.len(),
        ticked_and_hidden: list.count_ticked_out_of_sight(),
    };
    Some(filter.write(app, width))
}

pub struct Filter<'page> {
    pub text: &'page str,
    pub is_typing: bool,
    pub shown: usize,
    pub all: usize,
    pub ticked_and_hidden: usize,
}

impl Filter<'_> {
    pub fn write(&self, app: &App, width: usize) -> Line<'static> {
        let (shown, all, hidden) = (self.shown, self.all, self.ticked_and_hidden);
        let hidden = if hidden > 0 {
            format!(", {} hidden and still selected", say_count(hidden, "item"))
        } else {
            String::new()
        };
        let end = format!("   {shown} of {all} shown{hidden}");
        let typed = if self.is_typing { "_" } else { "" };
        let room = width.saturating_sub(end.len() + 5);
        let filter = cut_middle(self.text, room, &app.theme.symbols);
        Line::from(vec![
            Span::styled(" / ", app.theme.palette.title),
            Span::raw(format!("{filter}{typed}")),
            Span::styled(end, app.theme.palette.accent),
        ])
    }
}

pub fn name_remote_engines(
    app: &App,
    findings: &Findings,
    width: usize,
    most: usize,
) -> Vec<Line<'static>> {
    let mut engines = findings.engines.iter();
    if engines.all(|engine| engine.is_local) {
        return Vec::new();
    }
    name_engines(app, findings, width, most)
}
