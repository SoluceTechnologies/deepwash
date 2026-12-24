use deepwash_core::model::{DockerKind, Item, NOT_TICKED, Size};
use deepwash_core::sanitize::{clean_text, escape_text};

use super::Painter;
use super::painter::Colour;
use super::plan::{
    LEGEND, NOTHING_FOUND, advise_to_choose, describe_mark, describe_notes, describe_totals,
    explain,
};
use crate::out::words::{find_width, say_size};
use crate::run::{EngineSummary, Findings, find_kind, is_at};

const NOTHING_PASSES: &str = "Nothing here passes the filters.\n";
const INDENT: &str = "        ";
const NAME: &str = "Name";
const STATE: &str = "State";
const COMPOSE_PROJECT: &str = "Compose project";

pub fn describe_engines(findings: &Findings, painter: Painter) -> String {
    let items = &findings.plan.items;
    let mut text = String::new();
    if !items.is_empty() {
        text.push_str(LEGEND);
    }
    let table = Table {
        findings,
        painter,
        size_width: find_width(items.iter().map(say_size_of)),
    };
    let usable = findings.engines.iter();
    for engine in usable.filter(|engine| engine.problem.is_none()) {
        text.push_str(&table.describe_engine(engine));
    }
    text.push('\n');
    text.push_str(&describe_totals(findings, painter));
    text.push_str(advise_to_choose(findings));
    text.push_str(&describe_notes(findings));
    text
}

pub fn name_engine(engine: &EngineSummary, painter: Painter) -> String {
    let colour = if engine.is_local {
        Colour::Bold
    } else {
        Colour::Red
    };
    painter.paint(colour, &engine.describe())
}

struct Table<'a> {
    findings: &'a Findings,
    painter: Painter,
    size_width: usize,
}

impl Table<'_> {
    fn describe_engine(&self, engine: &EngineSummary) -> String {
        let title = name_engine(engine, self.painter);
        let mut text = format!("\n{title}\n");
        let items = self.findings.plan.items.iter();
        let items: Vec<&Item> = items.filter(|item| is_at(item, engine)).collect();
        if items.is_empty() {
            let mut hidden = self.findings.plan.hidden.iter();
            let is_all_hidden = hidden.any(|item| is_at(item, engine));
            text.push_str(if is_all_hidden {
                NOTHING_PASSES
            } else {
                NOTHING_FOUND
            });
        }
        let end_of_title = format!(" ({})", escape_text(engine.name.as_ref()));
        for group in items.chunk_by(|item, next| item.group == next.group) {
            let title = group.first().map_or("", |item| &item.group);
            let title = title.strip_suffix(&end_of_title).unwrap_or(title);
            text.push_str(&format!("\n{}\n", clean_text(title.as_ref())));
            for item in group {
                text.push_str(&self.describe_item(item));
            }
        }
        text
    }

    fn describe_item(&self, item: &Item) -> String {
        let mark = describe_mark(item, self.findings, self.painter);
        let size = say_size_of(item);
        let label = clean_text(item.label.as_ref());
        let width = self.size_width;
        let mut row = format!("  {mark} {size:>width$}  {label}\n");
        let facts = describe_facts(item);
        let reasons = explain(item, self.findings);
        for line in facts.into_iter().chain(reasons).chain([item.id.clone()]) {
            let line = self.painter.paint(Colour::Dim, &clean_text(line.as_ref()));
            row.push_str(&format!("{INDENT}{line}\n"));
        }
        row
    }
}

pub fn say_size_of(item: &Item) -> String {
    let is_network = find_kind(item) == Some(DockerKind::Network);
    if is_network && item.size == Size::Exact(0) {
        String::new()
    } else {
        say_size(item.size)
    }
}

fn describe_facts(item: &Item) -> Option<String> {
    let facts = list_facts(item);
    (!facts.is_empty()).then(|| facts.join("; "))
}

pub fn list_facts(item: &Item) -> Vec<String> {
    let is_shown = |name: &str| name != NOT_TICKED && name != NAME;
    let details = item.details.iter().filter(|(name, _)| is_shown(name));
    let mut facts: Vec<String> = details
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    let has = |wanted: &str| item.details.iter().any(|(name, _)| name == wanted);
    if has(STATE) && !has(COMPOSE_PROJECT) {
        facts.push(format!("{COMPOSE_PROJECT}: none"));
    }
    facts
}
