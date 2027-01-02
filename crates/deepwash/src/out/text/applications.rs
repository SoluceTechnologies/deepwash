use std::collections::HashSet;
use std::time::SystemTime;

use deepwash_core::model::{Item, State};
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::facts::list_facts;
use super::mark::Mark;
use super::painter::Colour;
use super::plan::{LEGEND, describe_mark, describe_notes, describe_totals, explain_mark};
use crate::out::words::{find_width, name_source_of_applications, say_age, say_size};
use crate::run::{Findings, is_left_behind, say_what_it_takes, tell_namesakes_apart};

pub const CAN_GO: &str = "Can be uninstalled";
pub const CANNOT_GO: &str = "Cannot be uninstalled from here";
const INDENT: &str = "        ";
const HOW_TO_NAME_ONE: &str = "To uninstall an application, give its name, such as 'deepwash uninstall NAME'. The list then says what goes with it, or why it cannot go.\n";
const HOW_TO_TAKE_MORE: &str =
    "What an application leaves behind goes only when you give its full path to --select.\n";

pub fn describe_applications(findings: &Findings, painter: Painter) -> String {
    let items = &findings.plan.items;
    let table = Table {
        findings,
        painter,
        now: SystemTime::now(),
        size_width: find_width(items.iter().map(|item| say_size(item.size))),
    };
    let stays = items.iter().filter(|item| item.state != State::Available);
    let stays: HashSet<&str> = stays.map(|item| item.id.as_str()).collect();
    let (staying, going): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|item| {
        let application = item.blocked_by.first().unwrap_or(&item.id);
        stays.contains(application.as_str())
    });
    let mut text = LEGEND.to_string();
    for (title, items) in [(CAN_GO, going), (CANNOT_GO, staying)] {
        if !items.is_empty() {
            text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, title)));
            let rows = items.iter().map(|item| table.describe_item(item));
            text.extend(rows);
        }
    }
    text.push('\n');
    text.push_str(&describe_totals(findings, painter));
    if findings.is_about_named_ones {
        let could_take_more = items
            .iter()
            .any(|item| is_left_behind(item) && !findings.selection.holds(item));
        text.push_str(if could_take_more {
            HOW_TO_TAKE_MORE
        } else {
            ""
        });
    } else {
        text.push_str(HOW_TO_NAME_ONE);
    }
    text.push_str(&describe_notes(findings));
    text
}

struct Table<'a> {
    findings: &'a Findings,
    painter: Painter,
    now: SystemTime,
    size_width: usize,
}

impl Table<'_> {
    fn describe_item(&self, item: &Item) -> String {
        let is_ticked = self.findings.selection.holds(item);
        let mark = describe_mark(item, self.findings, self.painter);
        let size = say_size(item.size);
        let width = self.size_width;
        let label = clean_text(item.label.as_ref());
        let age = item.last_used.map(|date| say_age(Some(date), self.now));
        let is_below = is_left_behind(item);
        let (indent, beside) = if is_below {
            let age = age.map(|age| format!(", changed {age}"));
            ("    ", age.unwrap_or_default())
        } else {
            let age = age.map(|age| format!(", last used {age}"));
            let source = clean_text(name_source_of_applications(&item.group).as_ref());
            let package = tell_namesakes_apart(item, &self.findings.plan.items);
            let package = package.map(|package| format!(", {}", clean_text(package.as_ref())));
            let more = [package, age].into_iter().flatten().collect::<String>();
            ("", format!(" ({source}{more})"))
        };
        let why = match &item.state {
            State::Available => {
                let takes = say_what_it_takes(item);
                takes.map_or(String::new(), |takes| format!(": {takes}"))
            }
            State::Protected(why) | State::Skipped(why) => format!(": {}", why.in_short),
        };
        let mut text = format!("  {indent}{mark} {size:>width$}  {label}{beside}{why}\n");
        let says_all = is_ticked || self.findings.is_about_named_ones;
        let facts = if says_all {
            let id = (!is_below).then(|| item.id.clone());
            id.into_iter().chain(list_facts(item)).collect()
        } else {
            Vec::new()
        };
        let path = item.find_path().filter(|_| is_below && !says_all);
        let path = path.map(|path| path.to_string_lossy().into_owned());
        let says_why = says_all && Mark::choose(item, is_ticked) != Mark::NotTicked;
        let reasons = explain_mark(item, is_ticked).into_iter();
        let reasons = reasons.filter(|_| says_why);
        for line in path.into_iter().chain(facts).chain(reasons) {
            let line = self.painter.paint(Colour::Dim, &clean_text(line.as_ref()));
            text.push_str(&format!("{indent}{INDENT}{line}\n"));
        }
        text
    }
}
