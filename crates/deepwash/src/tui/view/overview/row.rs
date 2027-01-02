use deepwash_core::model::Tool;
use ratatui::text::{Line, Span};

use crate::out::text::TO_THE_TRASH;
use crate::out::words::{name_tool, say_age, say_count};
use crate::tui::app::{App, Focus};
use crate::tui::list::{Phase, ToolList};
use crate::tui::text;
use crate::tui::view::fitting::measure;
use crate::tui::view::gauge::count_cells;

pub const WIDTH_OF_THE_NAMES: usize = 12;
pub const WIDTH_OF_A_SIZE: usize = 10;
pub const WIDTH_OF_A_TICKED_SIZE: usize = 11;
const WIDTH_WITHOUT_THE_BAR: usize = 54;
const LEAST_WIDTH_OF_A_BAR: usize = TO_THE_TRASH.len();
const MOST_WIDTH_OF_A_BAR: usize = 30;
const WIDTH_OF_A_SCAN: usize = 20;

pub fn choose_bar_width(width: usize) -> usize {
    let room = width.saturating_sub(WIDTH_WITHOUT_THE_BAR);
    room.clamp(LEAST_WIDTH_OF_A_BAR, MOST_WIDTH_OF_A_BAR)
}

pub fn write_row(app: &App, tool: Tool, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let list = app.list_of(tool);
    let is_pointed = tool == app.overview.pointed;
    let pointer = if is_pointed {
        app.theme.symbols.pointer
    } else {
        " "
    };
    let room = WIDTH_OF_THE_NAMES - 2;
    let name = format!("{pointer} {:<room$}", name_tool(tool));
    let mut line = Line::from(Span::styled(name, palette.title));
    match &list.phase {
        Phase::NotStarted => {}
        Phase::Scanning { .. } => describe_scan(app, list, width, &mut line),
        Phase::Failed(failure) => {
            line.push_span(Span::styled(failure.in_short, palette.danger));
        }
        Phase::Ready => line.extend(describe_result(app, list, width)),
    }
    if is_pointed && app.focus == Focus::Panel {
        line.push_span(" ".repeat(width.saturating_sub(line.width())));
        for span in &mut line.spans {
            span.style = span.style.patch(palette.cursor);
        }
    }
    line
}

fn describe_scan(app: &App, list: &ToolList, width: usize, line: &mut Line<'static>) {
    let palette = &app.theme.palette;
    let found = say_count(list.findings.plan.items.len(), "item");
    let spinner = app.choose_frame_of_spinner();
    let looking = format!("{spinner} {} {found}", text::LOOKING);
    let looking = format!("{looking:<WIDTH_OF_A_SCAN$}");
    line.push_span(Span::styled(looking, palette.accent));
    let Some(last) = app.overview.find_last_total(list.tool) else {
        return;
    };
    let size = app.theme.symbols.write_size(last.size);
    let size = format!("  {} {size}", text::LAST_TIME);
    line.push_span(Span::styled(size, palette.faint));
    let age = format!(", {}", say_age(Some(last.at), app.tell_time()));
    if line.width() + measure(&age) < width {
        line.push_span(Span::styled(age, palette.faint));
    }
}

fn describe_result(app: &App, list: &ToolList, width: usize) -> Vec<Span<'static>> {
    let palette = &app.theme.palette;
    let could_be_freed = &list.could_be_freed;
    let bar = choose_bar_width(width);
    let start = if could_be_freed.goes_to_the_trash {
        Span::styled(format!("{TO_THE_TRASH:<bar$}"), palette.faint)
    } else {
        let cells = count_cells_of_a_bar(app, list, bar);
        let full = app.theme.symbols.full.repeat(cells);
        Span::styled(format!("{full:<bar$}"), palette.accent)
    };
    let write = |size| app.theme.symbols.write_short_size(size);
    let size = write(could_be_freed.size);
    let ticked = write(list.total);
    let (all, chosen) = (say_count(could_be_freed.items, "item"), list.ticks.count());
    let count = if could_be_freed.items == 0 {
        all
    } else {
        format!("{chosen} of {all}")
    };
    vec![
        start,
        Span::styled(format!("{size:>WIDTH_OF_A_SIZE$}"), palette.size),
        Span::styled(format!("{ticked:>WIDTH_OF_A_TICKED_SIZE$}"), palette.size),
        Span::raw(format!("  {count}")),
    ]
}

fn count_cells_of_a_bar(app: &App, list: &ToolList, width: usize) -> usize {
    let lists = Tool::IN_THE_OVERVIEW.iter().map(|tool| app.list_of(*tool));
    let compared = lists.filter(|list| list.is_ready() && !list.could_be_freed.goes_to_the_trash);
    let sizes = compared.map(|list| list.could_be_freed.size.known_bytes());
    let biggest = sizes.max().unwrap_or_default();
    let bytes = list.could_be_freed.size.known_bytes();
    count_cells(bytes, biggest, width).max(usize::from(bytes > 0))
}
