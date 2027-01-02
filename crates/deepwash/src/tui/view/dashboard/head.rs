use std::time::Duration;

use deepwash_core::metrics::{Part, Penalty};
use ratatui::text::{Line, Span};

use super::card::choose_style;
use crate::commands::Sample;
use crate::out::sensor_names::{replace_subject, write_reason};
use crate::out::words::{list_parts, say_count, say_uptime};
use crate::tui::app::App;
use crate::tui::message::Screen;
use crate::tui::text;
use crate::tui::view::fitting::{cut_end, measure};

const LEAST_SPACE: usize = 3;
const ONE_MINUTE: Duration = Duration::from_secs(60);

pub fn write_title(app: &App, width: usize) -> Option<Line<'static>> {
    let sample = app.dashboard.latest.as_ref()?;
    let palette = &app.theme.palette;
    let heaviest = sample.health.reasons.first();
    let style = heaviest.map(|reason| choose_style(app, reason.points));
    let score = text::say_score(sample.health.score);
    let reason = heaviest.map_or(text::NOTHING_COSTS_POINTS.into(), |reason| {
        write_reason_in_short(app, reason, sample)
    });
    let age = app.dashboard.find_age(app.now);
    let age = age.map(|age| text::say_read(&say_age_of_a_sample(age)));
    let width_of_the_age = age.as_ref().map_or(0, |age| measure(age) + LEAST_SPACE);
    let name = format!(" {}  ", Screen::Status.name());
    let taken = measure(&name) + measure(&score) + LEAST_SPACE + width_of_the_age;
    let reason = cut_end(&reason, width.saturating_sub(taken), &app.theme.symbols);
    let mut title = Line::from(vec![
        Span::styled(name, palette.title),
        Span::styled(score, style.unwrap_or(palette.title)),
        Span::styled(format!("  {reason}"), style.unwrap_or(palette.faint)),
    ]);
    let uptime = sample.snapshot.uptime.map(say_uptime);
    let uptime = uptime.map(|uptime| text::say_started(&uptime));
    let end = age.map(|age| (age, palette.accent));
    if let Some((end, style)) = end.or(uptime.map(|uptime| (uptime, palette.faint))) {
        let gap = width.saturating_sub(title.width() + measure(&end) + 1);
        if gap >= LEAST_SPACE - 1 {
            title.push_span(" ".repeat(gap));
            title.push_span(Span::styled(end, style));
        }
    }
    Some(title)
}

fn write_reason_in_short(app: &App, reason: &Penalty, sample: &Sample) -> String {
    match &reason.subject {
        Some(place) if reason.part == Part::Disks => {
            replace_subject(reason, &app.shorten_home(place))
        }
        _ => write_reason(reason, &sample.snapshot.sensors.temperatures),
    }
}

fn say_age_of_a_sample(age: Duration) -> String {
    if age < ONE_MINUTE {
        format!("{} s", age.as_secs())
    } else {
        say_uptime(age)
    }
}

pub fn list_banners(app: &App, width: usize) -> Vec<Line<'static>> {
    let Some(sample) = &app.dashboard.latest else {
        return Vec::new();
    };
    let health = &sample.health;
    let others = health.reasons.len().saturating_sub(1);
    let others = (others > 0).then(|| {
        let others = say_count(others, "more reason");
        format!("{others}, {} tells all", app.theme.symbols.right)
    });
    let unsure = (!health.not_checked.is_empty())
        .then(|| format!("{}: {}", text::NOT_CHECKED, list_parts(&health.not_checked)));
    let sentences: Vec<String> = others.into_iter().chain(unsure).collect();
    if sentences.is_empty() {
        return Vec::new();
    }
    let symbols = &app.theme.symbols;
    let sentence = cut_end(&sentences.join(". "), width.saturating_sub(2), symbols);
    vec![Line::styled(
        format!(" {sentence}"),
        app.theme.palette.accent,
    )]
}
