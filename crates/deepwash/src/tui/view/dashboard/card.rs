use deepwash_core::metrics::{Part, Percent};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::out::measures::{Measure, Reading, is_heavy, say_points};
use crate::tui::app::App;
use crate::tui::view::fitting::{cut_end, cut_middle, measure};
use crate::tui::view::meter::draw_meter;

const WIDTH_OF_A_BAR: usize = 12;
const WIDTH_OF_A_SHARE: usize = 5;
const WIDEST_LABEL: usize = 17;

pub struct Card<'draw> {
    pub app: &'draw App,
    pub width: usize,
    pub is_narrow: bool,
}

impl Card<'_> {
    pub fn write_all(
        &self,
        cards: impl Iterator<Item = (&'static str, Vec<Measure>)>,
    ) -> Vec<Line<'static>> {
        let cards = cards.filter(|(_, measures)| !measures.is_empty());
        cards
            .flat_map(|(title, measures)| self.write(title, &measures))
            .collect()
    }

    fn write(&self, title: &str, measures: &[Measure]) -> Vec<Line<'static>> {
        let mut lines = vec![write_rule(self.app, title, self.width)];
        let labels = measures.iter().map(|measured| self.write_label(measured));
        let widest = labels.map(|label| measure(&label)).max();
        let width_of_the_labels = widest.unwrap_or_default().min(WIDEST_LABEL);
        for measured in measures {
            if self.is_narrow {
                lines.push(self.write_measure(measured, width_of_the_labels, &[]));
                lines.extend(measured.facts.iter().map(|fact| self.write_fact(fact)));
            } else {
                lines.push(self.write_measure(measured, width_of_the_labels, &measured.facts));
            }
            if let Some(points) = measured.points {
                let style = choose_style(self.app, points);
                lines.push(Line::styled(format!("   ! {}", say_points(points)), style));
            }
        }
        lines
    }

    fn write_fact(&self, fact: &str) -> Line<'static> {
        let fact = self.cut(fact, self.width.saturating_sub(3));
        Line::styled(format!("   {fact}"), self.app.theme.palette.faint)
    }

    fn write_label(&self, measured: &Measure) -> String {
        if measured.part == Part::Disks {
            self.app.shorten_home(&measured.label)
        } else {
            measured.label.clone()
        }
    }

    fn write_measure(
        &self,
        measured: &Measure,
        width_of_the_labels: usize,
        facts: &[String],
    ) -> Line<'static> {
        let end = self.write_reading(measured);
        let width_of_the_end: usize = end.iter().map(Span::width).sum();
        let room = self.width.saturating_sub(width_of_the_end + 2);
        let room_for_the_label = if facts.is_empty() {
            room.saturating_sub(1)
        } else {
            width_of_the_labels.min(room)
        };
        let symbols = &self.app.theme.symbols;
        let label = cut_middle(&self.write_label(measured), room_for_the_label, symbols);
        let gap = width_of_the_labels.saturating_sub(measure(&label)) + 2;
        let facts = self.join_what_fits(facts, room.saturating_sub(width_of_the_labels + 3));
        let facts = if facts.is_empty() {
            facts
        } else {
            format!("{}{facts}", " ".repeat(gap))
        };
        let gap = room.saturating_sub(measure(&label) + measure(&facts));
        let mut spans = vec![
            Span::raw(format!(" {label}")),
            Span::styled(facts, self.app.theme.palette.faint),
            Span::raw(" ".repeat(gap)),
        ];
        spans.extend(end);
        Line::from(spans)
    }

    fn join_what_fits(&self, facts: &[String], room: usize) -> String {
        let counts = (1..=facts.len()).rev();
        let mut joined = counts.map(|count| facts[..count].join("; "));
        let fitting = joined.find(|facts| measure(facts) <= room);
        let first = facts.first().map(|fact| self.cut(fact, room));
        fitting.or(first).unwrap_or_default()
    }

    fn write_reading(&self, measured: &Measure) -> Vec<Span<'static>> {
        let points = measured.points;
        let cost = points.map(|points| choose_style(self.app, points));
        let written = measured.reading.write();
        match &measured.reading {
            Reading::Share(share) => self.write_share(*share, &written, cost),
            Reading::Value(_) => vec![Span::styled(written, cost.unwrap_or_default())],
            Reading::Awaited | Reading::NotAvailable | Reading::NotAsked => {
                vec![Span::styled(written, self.app.theme.palette.faint)]
            }
        }
    }

    fn write_share(
        &self,
        share: Percent,
        written: &str,
        cost: Option<Style>,
    ) -> Vec<Span<'static>> {
        let theme = &self.app.theme;
        let full = cost.unwrap_or(theme.palette.accent);
        let bar = draw_meter(Some(share.value() / 100.0), WIDTH_OF_A_BAR, full, theme);
        let written = format!(" {written:>WIDTH_OF_A_SHARE$}");
        let written = Span::styled(written, cost.unwrap_or_default());
        bar.into_iter().chain([written]).collect()
    }

    fn cut(&self, text: &str, room: usize) -> String {
        cut_end(text, room, &self.app.theme.symbols)
    }
}

pub fn write_rule(app: &App, title: &str, width: usize) -> Line<'static> {
    let (palette, symbols) = (&app.theme.palette, &app.theme.symbols);
    let rest = width.saturating_sub(measure(title) + 3);
    Line::from(vec![
        Span::styled(symbols.horizontal, palette.accent),
        Span::styled(format!(" {title} "), palette.title),
        Span::styled(symbols.horizontal.repeat(rest), palette.accent),
    ])
}

pub fn choose_style(app: &App, points: u8) -> Style {
    if is_heavy(points) {
        app.theme.palette.danger
    } else {
        app.theme.palette.size
    }
}
