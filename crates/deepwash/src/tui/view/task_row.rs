use deepwash_core::model::{Risk, State};
use deepwash_core::providers::{
    ANSWER, Usefulness, find_upkeep_detail, is_upkeep_report, read_need,
};
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::fitting::{cut_end, cut_middle, measure};
use super::item_row::ItemRow;
use super::line_writer::LineWriter;
use crate::out::text::has_nothing_to_say;
use crate::tui::app::App;
use crate::tui::text;

const WIDTH_OF_THE_MARK: usize = 3;
const LEAST_ROOM_FOR_AN_ANSWER: usize = 20;

impl ItemRow<'_> {
    pub(super) fn write_task(&self, app: &App, area: Rect) -> Line<'static> {
        let palette = &app.theme.palette;
        let symbols = &app.theme.symbols;
        let mut line = LineWriter::new(area.width.into());
        let pointer = if self.is_at_cursor {
            symbols.pointer
        } else {
            " "
        };
        line.push(Span::styled(pointer, palette.title));
        line.push(if is_upkeep_report(self.item) {
            Span::raw(" ".repeat(WIDTH_OF_THE_MARK))
        } else {
            self.write_mark(app)
        });
        line.push(Span::raw("  "));
        let label = app.write_label(&self.item.label);
        let room_beside = line.room.saturating_sub(measure(&label) + 2);
        let hint = self.write_hint_of_a_task(app, room_beside);
        let room = line.room.saturating_sub(measure(&hint.content) + 2);
        let label = cut_middle(&label, room, symbols);
        let left = room.saturating_sub(measure(&label) + 2);
        let style = if has_nothing_to_say(self.item) {
            palette.faint
        } else {
            ratatui::style::Style::new()
        };
        line.push(Span::styled(label, style));
        if left >= LEAST_ROOM_FOR_AN_ANSWER && !has_nothing_to_say(self.item) {
            let answer = find_upkeep_detail(self.item, ANSWER).unwrap_or_default();
            let answer = cut_end(&clean_text(answer.as_ref()), left, symbols);
            line.push(Span::styled(format!("  {answer}"), palette.faint));
        }
        let gap = line.room.saturating_sub(measure(&hint.content) + 1);
        line.push(Span::raw(" ".repeat(gap)));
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

    fn write_hint_of_a_task(&self, app: &App, room: usize) -> Span<'static> {
        let need = self.write_need(app);
        let is_excluded = self.findings.selection.excludes(self.item);
        if is_excluded || !self.item.target.needs_a_password() {
            return need;
        }
        let both = format!("{}, {}", need.content, text::ADMINISTRATOR);
        if measure(&both) <= room {
            Span::styled(both, need.style)
        } else {
            Span::styled(text::ADMINISTRATOR, need.style)
        }
    }

    fn write_need(&self, app: &App) -> Span<'static> {
        let palette = &app.theme.palette;
        if self.findings.selection.excludes(self.item) {
            return Span::styled(text::STAYS_UNDONE, palette.accent);
        }
        let is_report = is_upkeep_report(self.item);
        let is_available = self.item.state == State::Available;
        match read_need(self.item) {
            Some(Usefulness::NotNeeded) => Span::styled(text::FINE, palette.faint),
            _ if !is_report && !is_available => Span::styled(text::NOT_AVAILABLE, palette.faint),
            _ if self.item.risk == Risk::Data => Span::styled(text::DELETES_FILES, palette.danger),
            Some(Usefulness::Needed) if is_report => Span::styled(text::LOOK_AT_THIS, palette.size),
            Some(Usefulness::Needed) => Span::styled(text::USEFUL_NOW, palette.size),
            Some(Usefulness::OnRequest) => Span::styled(text::IF_YOU_NEED_IT, palette.faint),
            _ => Span::styled(text::NEED_NOT_KNOWN, palette.faint),
        }
    }
}
