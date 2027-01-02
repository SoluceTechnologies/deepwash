use deepwash_core::model::{Item, State};
use deepwash_core::providers::{
    ANSWER, CHANGES, FOUND, SHOWS_MORE, WHY, find_upkeep_detail, is_upkeep_report, read_need,
};
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::facts::write_command;
use super::painter::Colour;
use super::plan::{describe_mark, describe_notes, explain_mark};
use crate::out::words::say_count;
use crate::run::Findings;

const LEGEND: &str = "[x] selected   [ ] not selected   [-] nothing to do\n";
const NOTHING_TO_LIST: &str = "Deepwash has no check for this computer.\n";
const HOW_TO_CHOOSE: &str = "To change what is selected, give the last line below a task, its name, to --select or --exclude.\n";
const MARK_OF_A_REPORT: &str = "   ";
const INDENT: &str = "        ";
const ON_REQUEST: &str = "on_request";

pub(super) fn describe_upkeep(findings: &Findings, painter: Painter) -> String {
    let items = &findings.plan.items;
    let mut text = if items.is_empty() {
        NOTHING_TO_LIST.to_string()
    } else {
        LEGEND.to_string()
    };
    for group in items.chunk_by(|item, next| item.group == next.group) {
        let title = group.first().map_or("", |item| &item.group);
        text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, title)));
        let blocks = group.iter().map(|item| describe(item, findings, painter));
        text.push_str(&blocks.collect::<String>());
    }
    text.push('\n');
    text.push_str(&count_tasks(findings));
    if items.iter().any(|item| item.state == State::Available) {
        text.push_str(HOW_TO_CHOOSE);
    }
    text.push_str(&describe_notes(findings));
    text
}

pub(super) fn count_tasks(findings: &Findings) -> String {
    let items = findings.plan.items.iter();
    let tasks = items.filter(|item| item.state == State::Available).count();
    let ticked = findings.count_ticked();
    let mut text = format!("Selected: {}\n", say_count(ticked, "task"));
    if tasks > ticked {
        text.push_str(&format!(
            "Not selected: {}\n",
            say_count(tasks - ticked, "task")
        ));
    }
    text
}

fn describe(item: &Item, findings: &Findings, painter: Painter) -> String {
    let mark = if is_upkeep_report(item) {
        MARK_OF_A_REPORT.to_string()
    } else {
        describe_mark(item, findings, painter)
    };
    let mut text = format!("  {mark} {}\n", clean_text(item.label.as_ref()));
    let is_ticked = findings.selection.holds(item);
    let most = if has_nothing_to_say(item) {
        1
    } else {
        usize::MAX
    };
    for line in list_sentences(item, is_ticked).into_iter().take(most) {
        let line = clean_text(line.as_ref());
        text.push_str(&format!("{INDENT}{}\n", painter.paint(Colour::Dim, &line)));
    }
    text
}

pub fn has_nothing_to_say(item: &Item) -> bool {
    read_need(item) == Some("not_needed")
}

pub fn list_sentences(item: &Item, is_ticked: bool) -> Vec<String> {
    let find = |name| find_upkeep_detail(item, name);
    let answer = find(ANSWER).unwrap_or_default();
    let answer = match find(FOUND) {
        Some(found) => format!("{answer}: {found}"),
        None => answer.to_string(),
    };
    let named = |name| find(name).map(|value| format!("{name}: {value}"));
    let cannot = match &item.state {
        State::Skipped(reason) | State::Protected(reason)
            if !is_upkeep_report(item) && !has_nothing_to_say(item) =>
        {
            Some(format!("not available: {reason}"))
        }
        _ => None,
    };
    let reasons = if item.state == State::Available {
        explain_mark(item, is_ticked)
    } else {
        Vec::new()
    };
    let why = named(WHY).filter(|_| read_need(item) != Some(ON_REQUEST));
    let command = write_command(item).map(|command| format!("Runs: {command}"));
    let sentences = [
        Some(answer),
        why,
        named(CHANGES),
        command,
        named(SHOWS_MORE),
    ];
    let id = (item.state == State::Available).then(|| item.id.clone());
    sentences
        .into_iter()
        .flatten()
        .chain(cannot)
        .chain(reasons)
        .chain(id)
        .collect()
}
