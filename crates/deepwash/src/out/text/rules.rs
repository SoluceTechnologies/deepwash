use deepwash_core::exec::{Emptied, OwnerRow};
use deepwash_core::model::Risk;
use deepwash_core::rules::{Place, Rule};
use deepwash_core::safety::System;

use super::Painter;
use super::mark::Mark;
use super::painter::Colour;
use crate::commands::RulesReport;
use crate::out::words::{SYSTEMS, find_width, name_family, name_system, say_count, say_source};

const ADVICE: &str =
    "'deepwash rules explain ID' says what one rule offers and why, on every system.\n";
const MADE_AGAIN: &str = "the program makes it again by itself";
const KEPT_VERSIONS: &str = "Of several versions, the one in use and the newest other one stay, or the two newest when none is known to be in use.\n";

pub fn describe_rules(report: &RulesReport, painter: Painter) -> String {
    let system = name_system(report.system);
    let mut text = format!(
        "Caches that 'deepwash clean' knows on {system}\n[x] selected by default   [ ] not selected by default: 'rules explain' says why\n"
    );
    let width = find_width(report.rules.iter().map(|rule| rule.id.clone()));
    for family in report
        .rules
        .chunk_by(|rule, next| rule.family == next.family)
    {
        let title = family.first().map_or("", |rule| name_family(rule.family));
        text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, title)));
        for rule in family {
            let (colour, mark) = if rule.is_ticked_by_default(report.system) {
                (Colour::Green, Mark::Ticked)
            } else {
                (Colour::Yellow, Mark::NotTicked)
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

pub fn explain_rule(rule: &Rule, system: System, painter: Painter) -> String {
    let title = painter.paint(Colour::Bold, &rule.id);
    let mut text = format!(
        "{title}  {}\nFamily: {}\n{}",
        rule.name,
        name_family(rule.family),
        say_what_it_does_by_default(rule)
    );
    if !rule.keep.is_empty() {
        let names = rule.keep.join(", ");
        text.push_str(&format!("These names stay: {names}\n"));
    }
    if !rule.unless_it_holds.is_empty() {
        let beginnings = rule.unless_it_holds.join(", ");
        text.push_str(&format!(
            "Left alone while it holds a name that starts with: {beginnings}\n"
        ));
    }
    if rule.versions.is_some() {
        text.push_str(KEPT_VERSIONS);
    }
    if !rule.skip_if_running.is_empty() {
        let programs = rule.skip_if_running.join(", ");
        text.push_str(&format!(
            "Left alone while one of these programs runs: {programs}\n"
        ));
    }
    text.push('\n');
    let mut places: Vec<&Place> = rule.places.iter().collect();
    places.sort_by_key(|place| place.system != system);
    for places in places.chunk_by(|place, next| place.system == next.system) {
        text.push_str(&describe_places(places));
    }
    let mut systems = SYSTEMS;
    systems.sort_by_key(|other| *other != system);
    for row in systems
        .iter()
        .filter_map(|system| rule.find_owner_row(*system))
    {
        text.push_str(&describe_command(row));
    }
    text.push_str("\nSources:\n");
    for source in &rule.sources {
        text.push_str(&format!("  {}\n", say_source(source)));
    }
    text
}

fn describe_places(places: &[&Place]) -> String {
    let system = places.first().map_or("", |place| name_system(place.system));
    let mut text = format!("Looks on {system} at:\n");
    let mut folders: Vec<(String, Vec<String>)> = Vec::new();
    for place in places {
        let path = place.pattern.to_string();
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
        match folders.iter_mut().find(|(known, _)| known == folder) {
            Some((_, names)) => names.push(name.into()),
            None => folders.push((folder.into(), vec![name.into()])),
        }
    }
    for (folder, names) in folders {
        text.push_str(&match names.as_slice() {
            [name] => format!("  {folder}/{name}\n"),
            names => format!("  in {folder}: {}\n", names.join(", ")),
        });
    }
    let moved_by = places.iter().find_map(|place| place.moved_by.as_ref());
    if let Some(moved_by) = moved_by {
        text.push_str(&format!(
            "  and where {} leads, in place of {}\n",
            moved_by.variable, moved_by.replaces
        ));
    }
    text
}

fn describe_command(row: &OwnerRow) -> String {
    let system = name_system(row.system);
    if !row.starts_a_program() {
        return format!(
            "On {system}, no program is started. Deepwash asks {system} to empty:\n  {}\n",
            row.write_folder()
        );
    }
    let rights = if row.needs_administrator {
        ", as the administrator"
    } else {
        ""
    };
    let what_it_does = match row.empties {
        Emptied::Whole(_) if row.empties_a_folder() => "It empties",
        Emptied::Whole(_) => "It removes",
        Emptied::Part(_) => "It removes a part of",
        Emptied::WritesIn(_) => "It writes files again in",
        Emptied::Nothing => "It changes no folder",
    };
    let also = row.write_what_else_changes();
    let also = (!also.is_empty()).then(|| format!("  It may also change {}\n", also.join(", ")));
    format!(
        "Runs on {system}{rights}:\n  {}\n  {what_it_does} {}\n{}{}",
        row.list_words().join(" "),
        row.write_folder(),
        also.unwrap_or_default(),
        say_which_file_is_started(row).unwrap_or_default()
    )
}

fn say_which_file_is_started(row: &OwnerRow) -> Option<String> {
    let is_found_in_path =
        row.system == System::Windows && !row.needs_administrator && row.starts_a_program();
    let program = row.program;
    is_found_in_path.then(|| {
        format!("  Only a {program}.exe in PATH is started. A {program}.cmd is not, and then nothing is offered\n")
    })
}

fn say_why_its_command_waits(rule: &Rule, system: System) -> Option<String> {
    let row = rule.find_owner_row(system)?;
    let reason = if row.needs_administrator {
        "its command needs the rights of the administrator".to_string()
    } else {
        format!("{} decides what goes", row.program)
    };
    (!row.may_be_preselected()).then_some(reason)
}

fn say_what_it_does_by_default(rule: &Rule) -> String {
    let systems = SYSTEMS.into_iter().filter(|system| rule.is_for(*system));
    let sentences = systems.map(|system| (system, say_what_it_does_on(rule, system)));
    let sentences: Vec<(System, String)> = sentences.collect();
    if let [(_, first), others @ ..] = sentences.as_slice()
        && others.iter().all(|(_, sentence)| sentence == first)
    {
        return format!("{first}\n");
    }
    let sentences = sentences.iter();
    sentences
        .map(|(system, sentence)| format!("{}: {sentence}\n", name_system(*system)))
        .collect()
}

fn say_what_it_does_on(rule: &Rule, system: System) -> String {
    let unless_recent = match rule.min_age_days {
        0 => String::new(),
        days => format!(", unless it changed in the last {days} days"),
    };
    match (&rule.caution, rule.risk) {
        (_, Risk::Safe) if !rule.is_ticked_by_default(system) => {
            let reason = say_why_its_command_waits(rule, system);
            format!("Not selected by default: {}", reason.unwrap_or_default())
        }
        (caution, Risk::Safe) => {
            let although = caution
                .iter()
                .map(|caution| format!(", although {caution}"));
            let although: String = although.collect();
            format!("Selected by default{unless_recent}: {MADE_AGAIN}{although}")
        }
        (Some(caution), _) => format!("Not selected by default: {caution}"),
        (None, _) => "Not selected by default".into(),
    }
}

#[cfg(test)]
mod tests;
