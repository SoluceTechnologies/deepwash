use ratatui::text::{Line, Span};

use super::card::choose_style;
use crate::out::words::{list_parts, say_count, say_uptime};
use crate::tui::app::App;
use crate::tui::message::Screen;
use crate::tui::text;
use crate::tui::view::fitting::{cut_end, measure};

const LEAST_SPACE_BEFORE_THE_UPTIME: usize = 3;

pub fn write_title(app: &App, width: usize) -> Option<Line<'static>> {
    let sample = app.dashboard.latest.as_ref()?;
    let palette = &app.theme.palette;
    let heaviest = sample.health.reasons.first();
    let style = heaviest.map(|reason| choose_style(app, reason.points));
    let score = text::say_score(sample.health.score);
    let reason = heaviest.map_or(text::NOTHING_COSTS_POINTS, |reason| &reason.text);
    let name = format!(" {}  ", Screen::Status.name());
    let room = width.saturating_sub(measure(&name) + measure(&score) + 3);
    let reason = cut_end(reason, room, &app.theme.symbols);
    let mut title = Line::from(vec![
        Span::styled(name, palette.title),
        Span::styled(score, style.unwrap_or(palette.title)),
        Span::styled(format!("  {reason}"), style.unwrap_or(palette.faint)),
    ]);
    let uptime = sample.snapshot.uptime.map(say_uptime);
    if let Some(uptime) = uptime.map(|uptime| text::say_started(&uptime)) {
        let gap = width.saturating_sub(title.width() + measure(&uptime) + 1);
        if gap >= LEAST_SPACE_BEFORE_THE_UPTIME {
            title.push_span(" ".repeat(gap));
            title.push_span(Span::styled(uptime, palette.faint));
        }
    }
    Some(title)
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
