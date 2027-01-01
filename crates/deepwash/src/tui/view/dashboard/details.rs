use deepwash_core::metrics::{Part, Snapshot};
use deepwash_core::sanitize::clean_text;
use ratatui::style::Style;
use ratatui::text::Line;

use super::card::choose_style;
use crate::commands::Sample;
use crate::out::gaps::find_gaps;
use crate::out::measures::{list_measures, say_degrees, say_points};
use crate::out::sensor_names::name_sensors;
use crate::out::text::{list_facts_of_the_computer, name_measure};
use crate::out::words::{list_parts, name_part, write_count};
use crate::tui::app::App;
use crate::tui::text;
use crate::tui::view::page::wrap_styled;

type Sentence = (String, Style);

pub fn describe_state(app: &App, width: usize) -> Vec<Line<'static>> {
    let Some(sample) = &app.dashboard.latest else {
        return Vec::new();
    };
    let snapshot = &sample.snapshot;
    let gaps = find_gaps(snapshot);
    let sections = [
        (
            text::say_score(sample.health.score),
            explain_score(app, sample),
        ),
        (
            text::NOT_AVAILABLE_HERE.into(),
            explain_gaps(snapshot, &gaps.not_available),
        ),
        (
            text::PARTLY_READ.into(),
            explain_gaps(snapshot, &gaps.partly_read),
        ),
        (text::EVERYTHING.into(), list_everything(sample)),
        (text::TEMPERATURES_AND_FANS.into(), list_sensors(snapshot)),
    ];
    let sections = sections.into_iter().filter(|(_, lines)| !lines.is_empty());
    let lines = sections.flat_map(|(title, sentences)| {
        let title = Line::styled(format!(" {title}"), app.theme.palette.title);
        let sentences = sentences.into_iter();
        let sentences = sentences.flat_map(|(text, style)| wrap_styled(&text, width, style));
        let mut lines: Vec<Line> = [title].into_iter().chain(sentences).collect();
        lines.push(Line::raw(""));
        lines
    });
    lines.collect()
}

fn write_plainly(sentences: impl Iterator<Item = String>) -> Vec<Sentence> {
    sentences.map(|text| (text, Style::new())).collect()
}

fn explain_score(app: &App, sample: &Sample) -> Vec<Sentence> {
    let health = &sample.health;
    let reasons = health.reasons.iter().map(|reason| {
        let sentence = format!("{}: {}", say_points(reason.points), reason.text);
        (sentence, choose_style(app, reason.points))
    });
    let mut sentences: Vec<Sentence> = reasons.collect();
    if sentences.is_empty() {
        sentences.push((text::NOTHING_COSTS_POINTS.into(), Style::new()));
    }
    if !health.not_checked.is_empty() {
        let unsure = list_parts(&health.not_checked);
        sentences.push((format!("{}: {unsure}", text::NOT_CHECKED), Style::new()));
    }
    sentences
}

fn explain_gaps(snapshot: &Snapshot, parts: &[Part]) -> Vec<Sentence> {
    let missing = snapshot.missing.iter();
    let missing = missing.filter(|missing| parts.contains(&missing.what));
    write_plainly(missing.map(|missing| {
        let why = clean_text(missing.why.as_ref());
        format!("{}: {why}", name_part(missing.what))
    }))
}

fn list_everything(sample: &Sample) -> Vec<Sentence> {
    let measures = list_measures(sample).into_iter().map(|measure| {
        let name = name_measure(&measure);
        let reading = format!("{name}: {}", measure.reading.write());
        let facts = [reading].into_iter().chain(measure.facts);
        facts.collect::<Vec<_>>().join("; ")
    });
    let facts = list_facts_of_the_computer(&sample.snapshot).into_iter();
    write_plainly(facts.chain(measures))
}

fn list_sensors(snapshot: &Snapshot) -> Vec<Sentence> {
    let sensors = &snapshot.sensors;
    let names = name_sensors(&sensors.temperatures).into_iter();
    let temperatures = sensors.temperatures.iter().zip(names);
    let temperatures = temperatures.map(|(sensor, name)| {
        let raw_name = clean_text(sensor.name.as_ref());
        let name = if name == raw_name {
            name
        } else {
            format!("{name} ({raw_name})")
        };
        let (degrees, limit) = say_degrees(sensor);
        format!("{name}: {degrees}; {limit}")
    });
    let fans = sensors.fans.iter().map(|fan| {
        let name = clean_text(fan.name.as_ref());
        let turns = write_count(fan.turns_per_minute, "turn");
        format!("{name}: {turns} a minute")
    });
    write_plainly(temperatures.chain(fans))
}
