use std::time::SystemTime;

use deepwash_core::model::{Item, Size, State};
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::out::words::{say_age, say_count, say_size};
use crate::run::Findings;

const INDENT_OF_REASONS: &str = "        ";
const LEGEND: &str = "[x] ticked   [ ] not ticked   [-] not available\n";
const KIND: &str = "Kind";

pub fn describe_plan(findings: &Findings, painter: Painter) -> String {
    let items = &findings.plan.items;
    let mut text = String::new();
    if items.is_empty() {
        text.push_str("Nothing that can be removed was found.\n");
    } else {
        text.push_str(LEGEND);
    }
    let table = Table {
        findings,
        painter,
        now: SystemTime::now(),
        size_width: find_width(items.iter().map(|item| say_size(item.size))),
    };
    for project in items.chunk_by(|item, next| item.group == next.group) {
        text.push_str(&table.describe_project(project));
    }
    text.push('\n');
    text.push_str(&describe_totals(findings));
    for note in &findings.plan.notes {
        text.push_str(&format!("Note: {}\n", clean_text(note.as_ref())));
    }
    text
}

struct Table<'a> {
    findings: &'a Findings,
    painter: Painter,
    now: SystemTime,
    size_width: usize,
}

impl Table<'_> {
    fn describe_project(&self, items: &[Item]) -> String {
        let name = items.first().map_or("", |item| &item.group);
        let name = self.painter.paint(Colour::Bold, &clean_text(name.as_ref()));
        let rows: String = items.iter().map(|item| self.describe_item(item)).collect();
        format!("\n{name}\n{rows}")
    }

    fn describe_item(&self, item: &Item) -> String {
        let (mark, colour) = match item.state {
            State::Protected(_) | State::Skipped(_) => ("[-]", Colour::Red),
            State::Available if self.findings.selection.holds(item) => ("[x]", Colour::Green),
            State::Available => ("[ ]", Colour::Yellow),
        };
        let mark = self.painter.paint(colour, mark);
        let size = say_size(item.size);
        let age = say_age(item.last_used, self.now);
        let label = clean_text(item.label.as_ref());
        let mut kinds = item.details.iter().filter(|(name, _)| name == KIND);
        let kind = kinds.next().map_or(String::new(), |(_, kind)| {
            format!(" ({})", clean_text(kind.as_ref()))
        });
        let width = self.size_width;
        let mut row = format!("  {mark} {size:>width$}  {age:>11}  {label}{kind}\n");
        for reason in self.explain(item) {
            let reason = self
                .painter
                .paint(Colour::Dim, &clean_text(reason.as_ref()));
            row.push_str(&format!("{INDENT_OF_REASONS}{reason}\n"));
        }
        row
    }

    fn explain(&self, item: &Item) -> Vec<String> {
        if let State::Protected(reason) | State::Skipped(reason) = &item.state {
            return vec![format!("not available: {reason}")];
        }
        let is_ticked = self.findings.selection.holds(item);
        let start = if is_ticked {
            "ticked, although"
        } else {
            "not ticked:"
        };
        let reasons = item.list_reasons_not_ticked();
        let mut reasons: Vec<String> = reasons.map(|reason| format!("{start} {reason}")).collect();
        if self.findings.excluded_ids.contains(&item.id) {
            reasons.insert(0, "not ticked: excluded by --exclude".into());
        } else if !is_ticked && reasons.is_empty() {
            reasons.push("not ticked: name it with --select to remove it".into());
        }
        reasons
    }
}

fn describe_totals(findings: &Findings) -> String {
    let (available, unavailable): (Vec<&Item>, Vec<&Item>) = findings
        .plan
        .items
        .iter()
        .partition(|item| item.state == State::Available);
    let (ticked, unticked): (Vec<&Item>, Vec<&Item>) = available
        .into_iter()
        .partition(|item| findings.selection.holds(item));
    let mut text = format!("Ticked: {}\n", describe_items(&ticked));
    if !unticked.is_empty() {
        text.push_str(&format!("Not ticked: {}\n", describe_items(&unticked)));
    }
    if !unavailable.is_empty() {
        let count = say_count(unavailable.len(), "item");
        text.push_str(&format!("Not available: {count}\n"));
    }
    if findings.hidden_count > 0 {
        let count = say_count(findings.hidden_count, "item");
        text.push_str(&format!("Hidden by the filters: {count}\n"));
    }
    if !findings.plan.items.is_empty() {
        text.push_str(
            "To change what is ticked, give the full path of an item to --select or --exclude.\n",
        );
    }
    text
}

fn describe_items(items: &[&Item]) -> String {
    let sizes = items.iter().map(|item| item.size);
    let total = sizes
        .reduce(|total, size| total + size)
        .unwrap_or(Size::Exact(0));
    format!("{}, {}", say_count(items.len(), "item"), say_size(total))
}

fn find_width(texts: impl Iterator<Item = String>) -> usize {
    texts.map(|text| text.chars().count()).max().unwrap_or(0)
}
