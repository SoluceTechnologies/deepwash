use deepwash_core::metrics::{Part, ProgramUse, Snapshot};
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::units::format_size;

use super::Painter;
use super::painter::Colour;
use crate::commands::Sample;
use crate::out::gaps::find_gaps;
use crate::out::measures::{Measure, is_heavy, list_measures, say_percent, say_points};
use crate::out::sensor_names::write_reason;
use crate::out::words::{find_width, list_parts, name_part, say_uptime};

const PROGRAMS_SHOWN: usize = 10;
const WIDTH_OF_A_SHARE: usize = 5;
const WIDTH_OF_A_SIZE: usize = 8;

pub fn describe_status(sample: &Sample, painter: Painter) -> String {
    let snapshot = &sample.snapshot;
    let mut text = describe_health(sample, painter);
    for fact in list_facts_of_the_computer(snapshot) {
        text.push_str(&format!("  {fact}\n"));
    }
    text.push('\n');
    let measures = list_measures(sample);
    let named: Vec<(String, &Measure)> = measures
        .iter()
        .map(|measure| (name_measure(measure), measure))
        .collect();
    let width_of_a_name = find_width(named.iter().map(|(name, _)| name.clone()));
    let readings = measures.iter().map(|measure| measure.reading.write());
    let width_of_a_reading = find_width(readings);
    for (name, measure) in named {
        let reading = format!("{:>width_of_a_reading$}", measure.reading.write());
        let reading = match measure.points {
            Some(points) => painter.paint(choose_colour(points), &reading),
            None => reading,
        };
        let points = measure.points.map(say_points);
        let facts: Vec<String> = measure.facts.iter().cloned().chain(points).collect();
        let line = format!(
            "  {name:<width_of_a_name$}  {reading}  {}",
            facts.join("; ")
        );
        text.push_str(&format!("{}\n", line.trim_end()));
    }
    text.push_str(&describe_programs(snapshot, painter));
    text.push_str(&describe_gaps(snapshot));
    text
}

fn choose_colour(points: u8) -> Colour {
    if is_heavy(points) {
        Colour::Red
    } else {
        Colour::Yellow
    }
}

pub fn list_facts_of_the_computer(snapshot: &Snapshot) -> Vec<String> {
    let name = snapshot.processor.name.as_ref();
    let name = name.map(|name| format!("Model of the processor: {}", clean_text(name.as_ref())));
    let uptime = snapshot.uptime.map(say_uptime);
    let uptime = uptime.map(|uptime| format!("Started {uptime} ago"));
    name.into_iter().chain(uptime).collect()
}

fn describe_health(sample: &Sample, painter: Painter) -> String {
    let health = &sample.health;
    let title = format!("Health {} of 100", health.score);
    let mut text = format!("{}\n", painter.paint(Colour::Bold, &title));
    for reason in &health.reasons {
        let points = format!("-{}", reason.points);
        let points = painter.paint(choose_colour(reason.points), &format!("{points:>5}"));
        let reason = write_reason(reason, &sample.snapshot.sensors.temperatures);
        text.push_str(&format!("{points}  {reason}\n"));
    }
    if !health.not_checked.is_empty() {
        let parts = list_parts(&health.not_checked);
        text.push_str(&format!("  Not checked: {parts}\n"));
    }
    text
}

pub fn name_measure(measure: &Measure) -> String {
    match measure.part {
        Part::Processor => "Processor".into(),
        Part::Memory => "Memory".into(),
        _ => measure.label.clone(),
    }
}

fn describe_programs(snapshot: &Snapshot, painter: Painter) -> String {
    let Some(programs) = &snapshot.programs else {
        return String::new();
    };
    let shown: Vec<&ProgramUse> = programs.iter().take(PROGRAMS_SHOWN).collect();
    let width = find_width(shown.iter().map(|program| name_program(program)));
    let width = width.max("Programs".len() + 2);
    let title = format!("{:<width$}  {:>WIDTH_OF_A_SHARE$}", "Programs", "use");
    let title = format!("{title}  {:>WIDTH_OF_A_SIZE$}", "memory");
    let mut text = format!("\n{}\n", painter.paint(Colour::Bold, &title));
    for program in shown {
        let (share, memory) = write_use(program);
        let name = name_program(program);
        text.push_str(&format!(
            "  {name:<width$}{share:>WIDTH_OF_A_SHARE$}  {memory:>WIDTH_OF_A_SIZE$}\n"
        ));
    }
    text
}

pub fn name_program(program: &ProgramUse) -> String {
    let name = clean_text(program.name.as_ref());
    if program.count > 1 {
        format!("{name} ({})", program.count)
    } else {
        name
    }
}

pub fn write_use(program: &ProgramUse) -> (String, String) {
    let share = program.processor.map_or(String::new(), say_percent);
    let memory = match program.memory {
        0 => String::new(),
        bytes => format_size(Size::Exact(bytes)),
    };
    (share, memory)
}

fn describe_gaps(snapshot: &Snapshot) -> String {
    let gaps = find_gaps(snapshot);
    let mut text = String::new();
    for (title, parts) in [
        ("Not available", gaps.not_available),
        ("Only a part could be read", gaps.partly_read),
    ] {
        if parts.is_empty() {
            continue;
        }
        text.push_str(&format!("\n{title}\n"));
        for missing in &snapshot.missing {
            if parts.contains(&missing.what) {
                let (part, why) = (name_part(missing.what), clean_text(missing.why.as_ref()));
                text.push_str(&format!("  {part}: {why}\n"));
            }
        }
    }
    text
}
