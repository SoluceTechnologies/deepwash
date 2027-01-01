use deepwash_core::model::Risk;
use deepwash_core::rules::Rule;

use super::Painter;
use super::mark::Mark;
use super::painter::Colour;
use crate::commands::RulesReport;
use crate::out::words::{find_width, name_family, name_system, say_count, say_source};

const ADVICE: &str =
    "'deepwash rules explain ID' says what one rule offers and why, on every system.\n";
const KEPT_VERSIONS: &str = "Of several versions, the one in use and the newest other one stay, or the two newest when none is known to be in use.\n";

pub fn describe_rules(report: &RulesReport, painter: Painter) -> String {
    let system = name_system(report.system);
    let mut text = format!(
        "Caches that 'deepwash clean' knows on {system}\n[x] selected by default   [ ] only listed, because it is slow to get back or may be unique\n"
    );
    let width = find_width(report.rules.iter().map(|rule| rule.id.clone()));
    for family in report
        .rules
        .chunk_by(|rule, next| rule.family == next.family)
    {
        let title = family.first().map_or("", |rule| name_family(rule.family));
        text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, title)));
        for rule in family {
            let (colour, mark) = match rule.risk {
                Risk::Safe => (Colour::Green, Mark::Ticked),
                Risk::Costly | Risk::Data => (Colour::Yellow, Mark::NotTicked),
            };
            let mark = painter.paint(colour, mark.write());
            text.push_str(&format!("  {mark} {:<width$}  {}\n", rule.id, rule.name));
        }
    }
    text.push_str(&format!("\n{}\n{ADVICE}", count_rules(report)));
    text
}

pub fn count_rules(report: &RulesReport) -> String {
    let here = say_count(report.rules.len(), "rule");
    let elsewhere = report.counts_elsewhere.iter();
    let elsewhere =
        elsewhere.map(|(system, count)| format!("{count} for {}", name_system(*system)));
    let elsewhere: Vec<String> = elsewhere.collect();
    format!(
        "{here} for {}, {}.",
        name_system(report.system),
        elsewhere.join(" and ")
    )
}

pub fn explain_rule(rule: &Rule, painter: Painter) -> String {
    let title = painter.paint(Colour::Bold, &rule.id);
    let mut text = format!(
        "{title}  {}\nFamily: {}\n{}",
        rule.name,
        name_family(rule.family),
        say_what_it_does_by_default(rule)
    );
    text.push('\n');
    for places in rule
        .places
        .chunk_by(|place, next| place.system == next.system)
    {
        let system = places.first().map_or("", |place| name_system(place.system));
        text.push_str(&format!("Looks on {system} at:\n"));
        for place in places {
            text.push_str(&format!("  {}\n", place.pattern));
        }
        let moved_by = places.iter().find_map(|place| place.moved_by.as_ref());
        if let Some(moved_by) = moved_by {
            text.push_str(&format!(
                "  and where {} leads, in place of {}\n",
                moved_by.variable, moved_by.replaces
            ));
        }
    }
    text.push('\n');
    if !rule.skip_if_running.is_empty() {
        let programs = rule.skip_if_running.join(", ");
        text.push_str(&format!(
            "Left alone while one of these programs runs: {programs}\n"
        ));
    }
    if !rule.keep.is_empty() {
        let names = rule.keep.join(", ");
        text.push_str(&format!("These names stay: {names}\n"));
    }
    if rule.versions.is_some() {
        text.push_str(KEPT_VERSIONS);
    }
    for source in &rule.sources {
        text.push_str(&format!("{}\n", say_source(source)));
    }
    text
}

fn say_what_it_does_by_default(rule: &Rule) -> String {
    let unless_recent = match rule.min_age_days {
        0 => String::new(),
        days => format!(", unless it changed in the last {days} days"),
    };
    match (&rule.caution, rule.risk) {
        (_, Risk::Safe) => format!("Selected by default{unless_recent}\n"),
        (Some(caution), _) => format!("Not selected by default: {caution}\n"),
        (None, _) => "Not selected by default\n".into(),
    }
}
