use deepwash_core::model::{Item, SelectionError, Tool};
use deepwash_core::providers::{SOURCE, find_upkeep_detail};
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

use super::fitting::measure;
use super::item_row::say_item_age;
use super::page::{Page, wrap_styled};
use crate::out::text::{explain_mark, has_a_size, list_facts, list_sentences};
use crate::out::words::say_source;
use crate::run::{Findings, find_rule, is_an_application};
use crate::tui::app::App;
use crate::tui::text;

const WIDTH_AROUND_THE_TITLE: usize = 4;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let list = app.find_list();
    let item = list.and_then(|list| list.find_item_at_cursor());
    let label = item.map_or(String::new(), |(_, item)| app.write_label(&item.label));
    page.put_titled_rule(area, 0, &label);
    let inside = Rect {
        y: area.y + 1,
        height: area.height - 1,
        ..area
    };
    let is_title_cut = measure(&label) + WIDTH_AROUND_THE_TITLE > area.width.into();
    let lines = describe_item_at_cursor(app, area.width.into(), is_title_cut);
    let height = usize::from(inside.height);
    let is_cut = lines.len() > height;
    page.put_all(inside, lines);
    if is_cut {
        let right = app.theme.symbols.right;
        let more = format!(" {} {right} ", text::MORE_WITH);
        page.put_right(area, 0, &Line::styled(more, app.theme.palette.accent));
    }
}

fn list_sources(item: &Item) -> impl Iterator<Item = String> {
    let sources = find_rule(item).map(|rule| &rule.sources);
    let title = sources.map(|_| text::SOURCES.to_string());
    let sources = sources.into_iter().flatten();
    title
        .into_iter()
        .chain(sources.map(|source| say_source(source)))
}

pub fn list_facts_and_age(app: &App, item: &Item, findings: &Findings) -> Vec<String> {
    let is_command = item.target.find_command_line().is_some();
    let age = if is_command {
        String::new()
    } else {
        say_item_age(app, item, findings)
    };
    let date = match item.tool {
        Tool::Docker => text::LAST_USE,
        Tool::Uninstall if is_an_application(item) => text::LAST_USE,
        Tool::Clean
        | Tool::Purge
        | Tool::Installer
        | Tool::Analyze
        | Tool::Uninstall
        | Tool::Optimize => text::LAST_CHANGE,
    };
    let age = (!age.is_empty()).then(|| format!("{date}: {age}"));
    age.into_iter().chain(list_facts(item)).collect()
}

fn describe_task(app: &App, item: &Item, is_ticked: bool, width: usize) -> Vec<Line<'static>> {
    let sentences = list_sentences(item, is_ticked).into_iter();
    let sentences = sentences.map(|sentence| (sentence, Style::new()));
    let source = find_upkeep_detail(item, SOURCE).map(say_source);
    let source = source.map(|source| (source, app.theme.palette.faint));
    sentences
        .chain(source)
        .flat_map(|(sentence, style)| wrap_styled(&clean_text(sentence.as_ref()), width, style))
        .collect()
}

pub fn describe_item_at_cursor(app: &App, width: usize, names_it: bool) -> Vec<Line<'static>> {
    let found = app
        .find_list()
        .and_then(|list| Some((list, list.find_item_at_cursor()?)));
    let Some((list, (position, item))) = found else {
        return Vec::new();
    };
    let palette = &app.theme.palette;
    let findings = &list.findings;
    if findings.way_out.is_about_tasks() {
        let sentences = describe_task(app, item, list.ticks.holds(position), width);
        let name = app.write_label(&item.label);
        let name = names_it.then(|| Line::styled(format!(" {name}"), palette.title));
        return name.into_iter().chain(sentences).collect();
    }
    let is_ticked = list.ticks.holds(position);
    let refusal = list
        .ticks
        .explain_refusal(&findings.plan, &findings.selection, position);
    let refusal = refusal.filter(|refusal| {
        !matches!(
            refusal,
            SelectionError::Unavailable { .. } | SelectionError::Blocked { .. }
        )
    });
    let refusal = if findings.selection.excludes(item) {
        Some((text::KEPT.into(), palette.accent))
    } else {
        refusal.map(|refusal| (app.shorten_home(&refusal.to_string()), palette.danger))
    };
    let size = has_a_size(item).then(|| app.theme.symbols.write_size(item.size));
    let facts = size
        .into_iter()
        .chain(list_facts_and_age(app, item, findings));
    let facts: Vec<String> = facts.collect();
    let plain = Style::new();
    let is_command = item.target.find_command_line().is_some();
    let says_more_than_the_path = is_command || item.find_path().is_none();
    let label = (names_it && says_more_than_the_path).then(|| (item.label.clone(), plain));
    let sentences = label
        .into_iter()
        .chain(refusal)
        .chain(
            explain_mark(item, is_ticked)
                .into_iter()
                .map(|reason| (reason, plain)),
        )
        .chain([(facts.join("; "), plain), (item.id.clone(), palette.faint)])
        .chain(list_sources(item).map(|source| (source, palette.faint)));
    sentences
        .flat_map(|(sentence, style)| wrap_styled(&clean_text(sentence.as_ref()), width, style))
        .collect()
}
