use std::time::SystemTime;

use deepwash_core::model::{Item, State, Tool};
use deepwash_core::providers::read_rule_id;
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::facts::{KIND, find_fact, list_facts, list_facts_of_a_command};
use super::painter::Colour;
use super::plan::{describe_items, describe_mark, explain};
use crate::out::words::{say_age, say_size};
use crate::run::{Findings, goes_to_the_trash};

const INDENT_OF_REASONS: &str = "        ";
const GOES_TO_THE_TRASH: &str = "goes to the Trash";
const GOES_FOR_GOOD: &str = "removed for good";

pub(super) struct Table<'a> {
    pub findings: &'a Findings,
    pub painter: Painter,
    pub now: SystemTime,
    pub size_width: usize,
}

impl Table<'_> {
    pub fn describe_group(&self, items: &[Item]) -> String {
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
        let kind = find_fact(item, KIND).map(|kind| clean_text(kind.as_ref()));
        let fate = say_where_it_goes(item).map(str::to_string);
        let beside: Vec<String> = kind.into_iter().chain(fate).collect();
        let beside = if beside.is_empty() {
            String::new()
        } else {
            format!(" ({})", beside.join(", "))
        };
        let width = self.size_width;
        let mut row = format!("  {mark} {size:>width$}  {age:>13}  {label}{beside}\n");
        let facts = if item.tool == Tool::Uninstall {
            list_facts(item)
        } else {
            list_facts_of_a_command(item).collect()
        };
        if item.tool == Tool::Uninstall || item.target.find_command_line().is_some() {
            let id = [item.id.clone()].into_iter();
            for line in id.chain(facts) {
                let line = self.painter.paint(Colour::Dim, &clean_text(line.as_ref()));
                row.push_str(&format!("{INDENT_OF_REASONS}{line}\n"));
            }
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

fn say_where_it_goes(item: &Item) -> Option<&'static str> {
    if item.state != State::Available {
        None
    } else if goes_to_the_trash(item) {
        Some(GOES_TO_THE_TRASH)
    } else {
        (item.tool == Tool::Installer).then_some(GOES_FOR_GOOD)
    }
}
