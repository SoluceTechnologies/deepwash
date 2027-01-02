use std::cmp::Reverse;
use std::time::SystemTime;

use deepwash_core::model::{Item, Size, State, add_sizes};
use deepwash_core::providers::read_rule_id;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::engines::describe_engines;
use super::facts::KIND;
use super::mark::Mark;
use super::painter::Colour;
use super::stakes::describe_stakes;
use crate::out::words::{find_width, name_family, say_age, say_count, say_size};
use crate::run::{Age, Findings, find_rule};

const INDENT_OF_REASONS: &str = "        ";
pub(super) const LEGEND: &str = "[x] selected   [ ] not selected   [-] not available\n";
pub const NOTHING_FOUND: &str = "Nothing that can be removed was found.\n";

pub fn describe_plan(findings: &Findings, painter: Painter) -> String {
    if !findings.engines.is_empty() {
        return describe_engines(findings, painter);
    }
    let items = &findings.plan.items;
    let mut text = String::new();
    if items.is_empty() {
        text.push_str(NOTHING_FOUND);
    } else {
        text.push_str(LEGEND);
    }
    let table = Table {
        findings,
        painter,
        now: SystemTime::now(),
        size_width: find_width(items.iter().map(|item| say_size(item.size))),
    };
    for family in items.chunk_by(|item, next| find_family(item) == find_family(next)) {
        let groups = family.chunk_by(is_in_the_same_group);
        let groups: String = groups.map(|group| table.describe_group(group)).collect();
        match family.first().and_then(find_family) {
            Some(name) => {
                text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, name)));
                text.push_str(&indent(&groups));
            }
            None => text.push_str(&groups),
        }
    }
    text.push('\n');
    text.push_str(&describe_totals(findings, painter));
    text.push_str(advise_to_choose(findings));
    text.push_str(&describe_notes(findings));
    text
}

fn find_family(item: &Item) -> Option<&'static str> {
    find_rule(item).map(|rule| name_family(rule.family))
}

fn indent(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.is_empty());
    lines.map(|line| format!("  {line}\n")).collect()
}

fn is_in_the_same_group(item: &Item, next: &Item) -> bool {
    item.group == next.group && read_rule_id(item) == read_rule_id(next)
}

pub(super) fn describe_notes(findings: &Findings) -> String {
    let notes = findings.plan.notes.iter();
    notes
        .map(|note| format!("Note: {}\n", clean_text(note.as_ref())))
        .collect()
}

fn is_command(item: &Item) -> bool {
    item.target.find_command_line().is_some()
}

struct Table<'a> {
    findings: &'a Findings,
    painter: Painter,
    now: SystemTime,
    size_width: usize,
}

impl Table<'_> {
    fn describe_group(&self, items: &[Item]) -> String {
        let first = items.first();
        let name = first.map_or("", |item| &item.group);
        let name = self.painter.paint(Colour::Bold, &clean_text(name.as_ref()));
        let name = match first.and_then(read_rule_id) {
            Some(rule) => {
                let rule = clean_text(rule.as_ref());
                let all: Vec<&Item> = items.iter().collect();
                let sum = (all.len() > 1).then(|| describe_items(&all, self.painter));
                let sum = sum.map_or(String::new(), |sum| format!(": {sum}"));
                format!("{name} (rule {rule}){sum}")
            }
            None => name,
        };
        let rows: String = items.iter().map(|item| self.describe_item(item)).collect();
        format!("\n{name}\n{rows}")
    }

    fn describe_item(&self, item: &Item) -> String {
        let mark = describe_mark(item, self.findings, self.painter);
        let size = say_size(item.size);
        let age = say_age(item.last_used, self.now);
        let label = clean_text(item.label.as_ref());
        let mut kinds = item.details.iter().filter(|(name, _)| name == KIND);
        let kind = kinds.next().map_or(String::new(), |(_, kind)| {
            format!(" ({})", clean_text(kind.as_ref()))
        });
        let width = self.size_width;
        let mut row = format!("  {mark} {size:>width$}  {age:>13}  {label}{kind}\n");
        if is_command(item) {
            let id = clean_text(item.id.as_ref());
            let id = self.painter.paint(Colour::Dim, &id);
            row.push_str(&format!("{INDENT_OF_REASONS}{id}\n"));
        }
        for reason in explain(item, self.findings) {
            let reason = self
                .painter
                .paint(Colour::Dim, &clean_text(reason.as_ref()));
            row.push_str(&format!("{INDENT_OF_REASONS}{reason}\n"));
        }
        row
    }
}

pub(super) fn describe_mark(item: &Item, findings: &Findings, painter: Painter) -> String {
    let mark = Mark::choose(item, findings.selection.holds(item));
    let colour = match mark {
        Mark::NotAvailable => Colour::Red,
        Mark::Ticked => Colour::Green,
        Mark::NotTicked => Colour::Yellow,
    };
    painter.paint(colour, mark.write())
}

pub(super) fn explain(item: &Item, findings: &Findings) -> Vec<String> {
    let is_ticked = findings.selection.holds(item);
    let mut reasons = explain_mark(item, is_ticked);
    if !is_ticked && reasons.is_empty() {
        reasons.push("not selected: name it with --select to remove it".into());
    }
    reasons
}

pub fn explain_mark(item: &Item, is_ticked: bool) -> Vec<String> {
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        return vec![format!("not available: {reason}")];
    }
    let start = if is_ticked {
        "selected, although"
    } else {
        "not selected:"
    };
    let reasons = item.list_reasons_not_ticked();
    reasons.map(|reason| format!("{start} {reason}")).collect()
}

pub(super) fn describe_totals(findings: &Findings, painter: Painter) -> String {
    let stakes = describe_stakes(findings, painter);
    format!("{}{stakes}", count_what_goes_and_stays(findings, painter))
}

pub fn count_what_goes_and_stays(findings: &Findings, painter: Painter) -> String {
    let (available, unavailable): (Vec<&Item>, Vec<&Item>) = findings
        .plan
        .items
        .iter()
        .partition(|item| item.state == State::Available);
    let (ticked, unticked): (Vec<&Item>, Vec<&Item>) = available
        .into_iter()
        .partition(|item| findings.selection.holds(item));
    let mut text = format!("Selected: {}\n", describe_items(&ticked, painter));
    if !unticked.is_empty() {
        text.push_str(&format!(
            "Not selected: {}\n",
            describe_items(&unticked, painter)
        ));
    }
    if !unavailable.is_empty() {
        let count = say_count(unavailable.len(), "item");
        text.push_str(&format!("Not available: {count}\n"));
    }
    if let Some(hidden) = say_hidden(findings) {
        text.push_str(&format!("{hidden}\n"));
    }
    text
}

pub fn say_hidden(findings: &Findings) -> Option<String> {
    let hidden = findings.plan.hidden.len();
    let count = say_count(hidden, "item");
    let explain = || {
        let reasons = explain_hidden(findings);
        format!("Hidden by the filters: {count}{reasons}")
    };
    (hidden > 0).then(explain)
}

pub(super) fn advise_to_choose(findings: &Findings) -> &'static str {
    let mut items = findings.plan.items.iter();
    let can_choose = if findings.engines.is_empty() {
        !findings.plan.items.is_empty()
    } else {
        items.any(|item| item.state == State::Available)
    };
    if !can_choose {
        ""
    } else if findings.takes_everything {
        "To keep something, give the last line below it, its identifier, to --exclude.\n"
    } else if findings.plan.items.iter().any(is_command) {
        "To change what is selected, give the full path of an item, or the line that starts with 'owner:' below a command, to --select or --exclude.\n"
    } else if findings.engines.is_empty() {
        "To change what is selected, give the full path of an item to --select or --exclude.\n"
    } else {
        "To change what is selected, give the last line below an item, its identifier, to --select or --exclude.\n"
    }
}

fn explain_hidden(findings: &Findings) -> String {
    if findings.engines.is_empty() {
        return String::new();
    }
    let hidden = &findings.plan.hidden;
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut count = |reason| match counts.iter_mut().find(|(known, _)| *known == reason) {
        Some((_, count)) => *count += 1,
        None => counts.push((reason, 1)),
    };
    if findings.filters.older_than.is_some() {
        for item in hidden {
            if let Age::Unknown(reason) = Age::read(item, &findings.engines) {
                count(reason);
            }
        }
    }
    if findings.filters.min_size.is_some() {
        let unmeasured = hidden.iter().filter(|item| item.size == Size::Unknown);
        unmeasured.for_each(|_| count("their size is not known"));
    }
    counts.sort_by_key(|(_, count)| Reverse(*count));
    let reasons = counts.iter();
    reasons
        .map(|(reason, count)| format!(", {count} of them because {reason}"))
        .collect()
}

fn describe_items(items: &[&Item], painter: Painter) -> String {
    let total = painter.write_size(add_sizes(items));
    format!("{}, {total}", say_count(items.len(), "item"))
}
