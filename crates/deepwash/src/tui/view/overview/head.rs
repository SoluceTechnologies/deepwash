use deepwash_core::model::{Size, Tool};
use ratatui::text::{Line, Span};

use super::row::{WIDTH_OF_A_SIZE, WIDTH_OF_A_TICKED_SIZE, WIDTH_OF_THE_NAMES, choose_bar_width};
use crate::out::text::{COULD_BE_FREED, TICKED};
use crate::run::{Answer, Total};
use crate::tui::app::App;
use crate::tui::list::{Phase, ToolList};
use crate::tui::overview::FreeSpace;
use crate::tui::text;
use crate::tui::view::gauge::{count_cells, write_gauge};

const WIDTH_OF_A_LABEL: usize = 8;
const WIDTH_OF_THE_GAUGE: usize = 20;

pub fn write_head(
    app: &App,
    width: usize,
    room: usize,
) -> (Vec<Line<'static>>, Option<Line<'static>>) {
    let disk = (room >= 2).then(|| write_disk(app, width));
    let total = (room >= 1).then(|| write_total(app));
    let title = (room >= 3).then(|| write_title_of_the_table(app, width));
    (disk.into_iter().chain(total).collect(), title)
}

fn write_label(label: &str) -> Span<'static> {
    Span::raw(format!(" {label:<WIDTH_OF_A_LABEL$}"))
}

fn write_disk(app: &App, width: usize) -> Line<'static> {
    let palette = &app.theme.palette;
    let mut line = Line::from(write_label(text::DISK));
    let (bytes, of) = match app.overview.free_space {
        FreeSpace::NotAskedYet => {
            line.push_span(Span::raw(text::WORKING));
            return line;
        }
        FreeSpace::NotKnown => {
            line.push_span(Span::raw(text::NOT_KNOWN));
            return line;
        }
        FreeSpace::Known { bytes, of } => (bytes, of),
    };
    if let Some(all) = of.filter(|all| *all > 0 && bytes <= *all) {
        let used = all - bytes;
        let cells = count_cells(used, all, WIDTH_OF_THE_GAUGE);
        line.extend(write_gauge(app, cells, WIDTH_OF_THE_GAUGE));
        let percent = count_cells(used, all, 100);
        line.push_span(Span::raw(format!("  {percent} % used, ")));
    }
    let free = app.theme.symbols.write_size(Size::Exact(bytes));
    line.push_span(Span::styled(free, palette.size));
    line.push_span(Span::raw(" free"));
    if line.width() + text::WHICH_DISK.len() < width {
        line.push_span(Span::styled(text::WHICH_DISK, palette.faint));
    }
    line
}

fn write_total(app: &App) -> Line<'static> {
    let palette = &app.theme.palette;
    let mut line = Line::from(write_label(text::TOTAL));
    let answers = Tool::IN_THE_OVERVIEW.iter();
    let total = Total::add_up(answers.map(|tool| (*tool, read_answer(app.list_of(*tool)))));
    if total.is_zero() {
        line.push_span(Span::raw(if total.is_awaited {
            text::WORKING.into()
        } else {
            total.explain_zero()
        }));
        return line;
    }
    let write = |size| Span::styled(app.theme.symbols.write_size(size), palette.size);
    line.push_span(write(total.could_be_freed));
    line.push_span(Span::raw(format!(" {COULD_BE_FREED}, ")));
    line.push_span(write(total.ticked));
    line.push_span(Span::raw(format!(" {TICKED}")));
    line
}

fn read_answer(list: &ToolList) -> Answer<'_> {
    match &list.phase {
        Phase::NotStarted | Phase::Scanning { .. } => Answer::Awaited,
        Phase::Failed(failure) => Answer::Failed(failure),
        Phase::Ready => Answer::Found {
            could_be_freed: &list.could_be_freed,
            ticked: list.total,
            why_nothing_may_go: list.findings.why_nothing_may_go,
        },
    }
}

fn write_title_of_the_table(app: &App, width: usize) -> Line<'static> {
    let start = " ".repeat(WIDTH_OF_THE_NAMES);
    let first = choose_bar_width(width) + WIDTH_OF_A_SIZE;
    let title = format!("{start}{COULD_BE_FREED:>first$}{TICKED:>WIDTH_OF_A_TICKED_SIZE$}");
    Line::styled(title, app.theme.palette.faint)
}
