use deepwash_core::model::{DockerKind, Item, Risk, State, Tool};
use deepwash_core::providers::PATH;
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, cut_middle, measure};
use super::line_writer::LineWriter;
use crate::out::text::{Mark, find_fact, find_short_fact, has_a_size, name_section};
use crate::out::way_out::WayOut;
use crate::out::words::{name_source_of_applications, say_age};
use crate::run::{
    Age, Findings, find_kind, is_an_application, is_left_behind, may_be_the_only_copy,
    say_what_it_takes, tell_namesakes_apart,
};
use crate::tui::app::App;
use crate::tui::text;

const WIDTH_OF_A_SIZE: usize = 8;
const WIDTH_OF_AN_AGE: usize = 13;
const LEAST_WIDTH_WITH_AN_AGE: usize = 74;
const LEAST_ROOM_FOR_A_LABEL: usize = 24;
const WIDTH_BESIDE_THE_LABEL: usize = 48;
const LEAST_ROOM_BESIDE: usize = 12;

pub fn shows_an_age(width: usize) -> bool {
    width >= LEAST_WIDTH_WITH_AN_AGE
}

pub struct ItemRow<'draw> {
    pub item: &'draw Item,
    pub findings: &'draw Findings,
    pub mark: Option<Mark>,
    pub is_at_cursor: bool,
    pub names_its_group: bool,
}

impl ItemRow<'_> {
    pub fn write(&self, app: &App, area: Rect) -> Line<'static> {
        if WayOut::of(self.item.tool).is_about_tasks() {
            return self.write_task(app, area);
        }
        let palette = &app.theme.palette;
        let width = usize::from(area.width);
        let mut line = LineWriter::new(width);
        let pointer = if self.is_at_cursor {
            app.theme.symbols.pointer
        } else {
            " "
        };
        line.push(Span::styled(pointer, palette.title));
        line.push(self.write_mark(app));
        let size = if has_a_size(self.item) {
            app.theme.symbols.write_short_size(self.item.size)
        } else {
            String::new()
        };
        line.push(Span::styled(
            format!(" {size:>WIDTH_OF_A_SIZE$}  "),
            palette.size,
        ));
        if shows_an_age(width) {
            let age = say_item_age(app, self.item, self.findings);
            line.push(Span::styled(
                format!("{age:>WIDTH_OF_AN_AGE$}  "),
                palette.faint,
            ));
        }
        let hint = self.write_hint(app);
        let room = line.room.saturating_sub(measure(&hint.content) + 2);
        self.write_name(app, room, !hint.content.is_empty(), &mut line);
        line.push(Span::raw(
            " ".repeat(line.room.saturating_sub(measure(&hint.content) + 1)),
        ));
        line.push(hint);
        line.push(Span::raw(" "));
        let mut spans = line.spans;
        if self.is_at_cursor {
            for span in &mut spans {
                span.style = span.style.patch(palette.cursor);
            }
        }
        Line::from(spans)
    }

    pub fn shows_whole_label(&self, app: &App, area: Rect, label: &str) -> bool {
        if label.len() + WIDTH_BESIDE_THE_LABEL <= area.width.into() {
            return true;
        }
        let row = self.write(app, area);
        row.spans.iter().any(|span| span.content.starts_with(label))
    }

    pub(super) fn write_mark(&self, app: &App) -> Span<'static> {
        let palette = &app.theme.palette;
        match self.mark {
            None => Span::raw("   "),
            Some(mark @ Mark::Ticked) => Span::styled(mark.write(), palette.success),
            Some(mark @ Mark::NotTicked) => Span::raw(mark.write()),
            Some(mark @ Mark::NotAvailable) => Span::styled(mark.write(), palette.faint),
        }
    }

    fn write_hint(&self, app: &App) -> Span<'static> {
        let palette = &app.theme.palette;
        if self.mark.is_some()
            && let Some(why) = self.say_why_not_available()
        {
            return Span::styled(why, palette.faint);
        }
        if self.findings.selection.excludes(self.item) {
            return Span::styled(text::STAYS, palette.accent);
        }
        if is_an_application(self.item) {
            let style = if may_be_the_only_copy(self.item) {
                palette.danger
            } else {
                palette.size
            };
            return Span::styled(say_what_it_takes(self.item).unwrap_or_default(), style);
        }
        match self.item.risk {
            Risk::Costly if is_left_behind(self.item) => Span::raw(""),
            Risk::Data if may_be_the_only_copy(self.item) => {
                Span::styled(text::MAY_BE_UNIQUE, palette.danger)
            }
            Risk::Data => Span::styled(text::MAY_BE_UNIQUE, palette.size),
            Risk::Costly => Span::styled(say_what_it_costs(self.item), palette.size),
            Risk::Safe => Span::raw(""),
        }
    }

    fn say_why_not_available(&self) -> Option<&'static str> {
        match &self.item.state {
            State::Available => None,
            State::Protected(why) | State::Skipped(why) => Some(why.in_short),
        }
    }

    fn write_name(&self, app: &App, room: usize, has_a_hint: bool, line: &mut LineWriter) {
        let label = app.write_label(&self.item.label);
        let is_below =
            !self.item.blocked_by.is_empty() && is_left_behind(self.item) && self.mark.is_some();
        let label = if is_below {
            format!("  {label}")
        } else {
            label
        };
        let fact = find_short_fact(self.item)
            .filter(|fact| self.mark.is_none() || self.say_why_not_available() != Some(*fact));
        let fact = fact.map(|fact| clean_text(fact.as_ref()));
        let beside = if self.names_its_group {
            let group = self.item.group.as_str();
            let group = if is_an_application(self.item) {
                name_source_of_applications(group)
            } else {
                group
            };
            let namesake = tell_namesakes_apart(self.item, &self.findings.plan.items);
            let group = namesake.as_deref().unwrap_or(group);
            let engine = self.findings.find_only_engine();
            let group = engine.map_or(group, |engine| name_section(group, engine));
            Some(clean_text(app.shorten_home(group).as_ref()))
        } else if is_left_behind(self.item) {
            let path = find_fact(self.item, PATH).unwrap_or_default();
            Some(clean_text(app.shorten_home(path).as_ref()))
        } else {
            fact
        };
        let symbols = &app.theme.symbols;
        let label_room = room.min(measure(&label));
        let left = room.saturating_sub(label_room + 2);
        let least = LEAST_ROOM_FOR_A_LABEL;
        let (label_room, beside_room) = if self.names_its_group && room > 2 * least && left < least
        {
            (room - least - 2, least)
        } else {
            (label_room, left)
        };
        let label = cut_middle(&label, label_room, symbols);
        let Some(beside) = beside.filter(|_| beside_room >= LEAST_ROOM_BESIDE) else {
            line.push(Span::raw(label));
            return;
        };
        let needed = if has_a_hint {
            measure(&beside).min(beside_room)
        } else {
            LEAST_ROOM_BESIDE
        };
        let column = line.room * 2 / 5;
        let gap = column
            .saturating_sub(measure(&label))
            .min(beside_room - needed);
        let beside = if self.names_its_group || is_left_behind(self.item) {
            cut_middle(&beside, beside_room - gap, symbols)
        } else {
            cut_end(&beside, beside_room - gap, symbols)
        };
        line.push(Span::raw(format!("{label}{}  ", " ".repeat(gap))));
        line.push(Span::styled(beside, app.theme.palette.faint));
    }
}

fn say_what_it_costs(item: &Item) -> &'static str {
    match find_kind(item) {
        _ if item.tool == Tool::Installer => text::DOWNLOADED_AGAIN,
        Some(DockerKind::Container) => text::LOSES_FILES,
        Some(DockerKind::Network) => text::LOSES_SETTINGS,
        _ => text::COSTLY,
    }
}

pub fn say_item_age(app: &App, item: &Item, findings: &Findings) -> String {
    if is_an_application(item) && item.last_used.is_none() {
        return String::new();
    }
    if findings.engines.is_empty() {
        return say_age(item.last_used, app.tell_time());
    }
    match Age::read(item, &findings.engines) {
        Age::Known { last_used, now } => say_age(Some(last_used), now),
        Age::Unknown(_) => String::new(),
    }
}
