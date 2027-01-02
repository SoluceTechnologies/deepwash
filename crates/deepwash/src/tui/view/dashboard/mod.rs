mod card;
mod details;
mod head;

use deepwash_core::metrics::{Part, ProgramUse};
use deepwash_core::model::{Item, Tool, add_sizes};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::areas::has_sidebar;
use super::fitting::{cut_end, measure};
use super::page::{Page, wrap_styled};
use card::{Card, write_rule};
pub use details::describe_state;
pub use head::{list_banners, write_title};

use crate::commands::Sample;
use crate::out::gaps::find_gaps;
use crate::out::measures::{Measure, Reading, list_measures};
use crate::out::text::{name_program, write_use};
use crate::out::words::{list_parts, say_count};
use crate::tui::app::App;
use crate::tui::text;

const LEAST_PROGRAMS: usize = 5;
const WIDTH_OF_A_SHARE: usize = 6;
const WIDTH_OF_A_SIZE: usize = 9;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(sample) = &app.dashboard.latest else {
        let spinner = app.choose_frame_of_spinner();
        let reading = format!("{spinner} {}", text::READING_THE_STATE);
        let accent = app.theme.palette.accent;
        return page.put_all(area, wrap_styled(&reading, area.width.into(), accent));
    };
    let room = count_lines_of_the_cards(app, area);
    let cards = Rect {
        height: u16::try_from(room).unwrap_or(area.height),
        ..area
    };
    let lines = lay_out(app, sample, area);
    page.put_all(cards, lines.into_iter().skip(app.dashboard.first_line));
    if let Some(gaps) = write_gaps(app, sample, area.width.into()) {
        page.put(area, room, &gaps);
    }
}

pub fn count_lines(app: &App, area: Rect) -> (usize, usize) {
    let Some(sample) = &app.dashboard.latest else {
        return (0, 0);
    };
    let count = lay_out(app, sample, area).len();
    (count, count_lines_of_the_cards(app, area))
}

fn count_lines_of_the_cards(app: &App, area: Rect) -> usize {
    let sample = app.dashboard.latest.as_ref();
    let gaps = sample.and_then(|sample| write_gaps(app, sample, area.width.into()));
    usize::from(area.height).saturating_sub(gaps.map_or(0, |_| 1))
}

fn write_gaps(app: &App, sample: &Sample, width: usize) -> Option<Line<'static>> {
    let gaps = find_gaps(&sample.snapshot);
    let named = [
        (text::NOT_AVAILABLE_HERE, &gaps.not_available),
        (text::PARTLY_READ, &gaps.partly_read),
    ];
    let named = named.into_iter().filter(|(_, parts)| !parts.is_empty());
    let named = named.map(|(title, parts)| format!("{title}: {}", list_parts(parts)));
    let sentence = named.collect::<Vec<_>>().join(". ");
    let sentence = cut_end(&sentence, width.saturating_sub(2), &app.theme.symbols);
    let line = Line::styled(format!(" {sentence}"), app.theme.palette.faint);
    (!sentence.is_empty()).then_some(line)
}

fn lay_out(app: &App, sample: &Sample, area: Rect) -> Vec<Line<'static>> {
    let width = usize::from(area.width);
    let room = count_lines_of_the_cards(app, area);
    let measures = list_measures(sample);
    let take = |parts: &[Part]| -> Vec<Measure> {
        let measures = measures.iter();
        let taken = measures.filter(|measure| parts.contains(&measure.part));
        taken.cloned().collect()
    };
    let mut disks = take(&[Part::Disks]);
    disks.extend(describe_engines(app));
    let left = [
        (text::PROCESSOR, take(&[Part::Processor, Part::Graphics])),
        (text::MEMORY, take(&[Part::Memory, Part::Swap])),
        (text::DISKS, disks),
    ];
    let sensors = take(&[Part::Temperatures, Part::Fans, Part::Battery]);
    let right = [
        (text::NETWORK, take(&[Part::Network])),
        (text::SENSORS, sensors),
    ];
    let programs = sample.snapshot.programs.as_deref();
    if !has_sidebar(app.size.0) {
        let card = Card {
            app,
            width,
            is_narrow: false,
        };
        let mut lines = card.write_all(left.into_iter().chain(right));
        let left_over = room.saturating_sub(lines.len());
        lines.extend(write_programs(app, programs, width, left_over));
        return lines;
    }
    let width_of_the_left = width.saturating_sub(1) / 2;
    let [left_card, right_card] = [width_of_the_left, width - width_of_the_left - 1];
    let [left_card, right_card] = [left_card, right_card].map(|width| Card {
        app,
        width,
        is_narrow: true,
    });
    let left = left_card.write_all(left.into_iter());
    let mut right = right_card.write_all(right.into_iter());
    let left_over = room.max(left.len()).saturating_sub(right.len());
    right.extend(write_programs(app, programs, right_card.width, left_over));
    put_side_by_side(left, right, width_of_the_left + 1)
}

fn describe_engines(app: &App) -> Option<Measure> {
    let list = app.list_of(Tool::Docker);
    let items: Vec<&Item> = list.findings.plan.items.iter().collect();
    if !list.is_ready() || items.is_empty() {
        return None;
    }
    let size = add_sizes(&items);
    let size = if list.findings.plan.is_incomplete {
        size.as_lower_bound()
    } else {
        size
    };
    let size = app.theme.symbols.write_size(size);
    let count = say_count(items.len(), "item");
    Some(Measure {
        part: Part::Disks,
        label: text::CONTAINER_ENGINES.into(),
        reading: Reading::Value(size),
        facts: vec![format!("{count} at the last scan")],
        points: None,
    })
}

fn write_programs(
    app: &App,
    programs: Option<&[ProgramUse]>,
    width: usize,
    room: usize,
) -> Vec<Line<'static>> {
    let Some(programs) = programs else {
        return Vec::new();
    };
    let count = room.saturating_sub(1).max(LEAST_PROGRAMS);
    let mut lines = vec![write_rule(app, text::PROGRAMS, width)];
    let shown = programs.iter().take(count);
    lines.extend(shown.map(|program| {
        let (share, memory) = write_use(program);
        let end = format!("{share:>WIDTH_OF_A_SHARE$} {memory:>WIDTH_OF_A_SIZE$}");
        let room = width.saturating_sub(measure(&end) + 2);
        let name = cut_end(&name_program(program), room, &app.theme.symbols);
        let gap = " ".repeat(room.saturating_sub(measure(&name)));
        Line::from(vec![
            Span::raw(format!(" {name}{gap}")),
            Span::styled(end, app.theme.palette.faint),
        ])
    }));
    lines
}

fn put_side_by_side(
    left: Vec<Line<'static>>,
    right: Vec<Line<'static>>,
    place_of_the_right: usize,
) -> Vec<Line<'static>> {
    let count = left.len().max(right.len());
    let (mut left, mut right) = (left.into_iter(), right.into_iter());
    let lines = (0..count).map(|_| {
        let mut line = left.next().unwrap_or_default();
        for span in &mut line.spans {
            span.style = line.style.patch(span.style);
        }
        line.style = Default::default();
        let gap = place_of_the_right.saturating_sub(line.width());
        line.push_span(" ".repeat(gap));
        let right = right.next().unwrap_or_default();
        let style = right.style;
        line.spans.extend(right.spans.into_iter().map(|span| {
            let style = style.patch(span.style);
            span.style(style)
        }));
        line
    });
    lines.collect()
}
