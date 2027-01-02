use deepwash_core::model::{Size, Tool};
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::banners::count_messages;
use super::fitting::{cut_end, measure};
use super::page::{Page, keep_first_lines, wrap_styled, wrap_with_mark};
use crate::exit::Failure;
use crate::out::text::{COULD_BE_FREED, FREE_SPACE, TICKED, say_problem};
use crate::out::words::{describe_tool, find_width, name_tool, say_age, say_count};
use crate::tui::app::{App, Focus};
use crate::tui::list::{Phase, ToolList};
use crate::tui::overview::FreeSpace;
use crate::tui::text;

const INDENT: &str = "   ";
const WIDTH_OF_A_LABEL: usize = COULD_BE_FREED.len();
const HEIGHT_WITH_LONG_PROBLEMS: u16 = 20;
const LINES_OF_A_PROBLEM: usize = 2;
const LINES_OF_A_LONG_PROBLEM: usize = 6;

struct Fact {
    label: &'static str,
    size: Size,
    end: String,
    style: Style,
}

struct Block {
    tool: Tool,
    lines: Vec<Line<'static>>,
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    page.put(area, 0, &write_free_space(app));
    let blocks = place_blocks_in_sight(app, area);
    let last = blocks.last();
    let end = last.map_or(0, |(first_line, block)| first_line + block.lines.len());
    let height = usize::from(area.height);
    let start = if end + 1 < height { end + 1 } else { end };
    let explanation = explain_ticks(app, area.width.into(), height.saturating_sub(start));
    for (index, line) in explanation.iter().enumerate() {
        page.put(area, start + index, line);
    }
    for (first_line, block) in blocks {
        for (index, line) in block.lines.iter().enumerate() {
            page.put(area, first_line + index, line);
        }
    }
}

fn explain_ticks(app: &App, width: usize, room: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for sentence in [text::NOTHING_GOES_UNCONFIRMED, text::WHERE_TO_CHANGE_TICKS] {
        let wrapped = wrap_styled(sentence, width, app.theme.palette.faint);
        if lines.len() + wrapped.len() <= room {
            lines.extend(wrapped);
        }
    }
    lines
}

pub fn find_tool_at(app: &App, area: Rect, line: u16) -> Option<Tool> {
    let line = usize::from(line - area.y);
    let mut blocks = place_blocks_in_sight(app, area).into_iter();
    let block = blocks.find(|(first, block)| (*first..first + block.lines.len()).contains(&line));
    block.map(|(_, block)| block.tool)
}

fn place_blocks_in_sight(app: &App, area: Rect) -> Vec<(usize, Block)> {
    let last_line = usize::from(area.height).saturating_sub(1);
    let mut blocks = place_blocks(app, area);
    blocks.retain(|(first, block)| {
        let shows_only_its_title = *first >= last_line && block.lines.len() > 1;
        block.tool == app.overview.pointed || !shows_only_its_title
    });
    blocks
}

fn place_blocks(app: &App, area: Rect) -> Vec<(usize, Block)> {
    let blocks = Tool::OFFERED.iter();
    let blocks: Vec<Block> = blocks.map(|tool| write_block(app, *tool, area)).collect();
    let needed: usize = blocks.iter().map(|block| block.lines.len() + 1).sum();
    let space = usize::from(needed < area.height.into());
    let mut line = 1;
    let mut placed = Vec::new();
    for block in leave_out_what_is_above(blocks, app.overview.pointed, area) {
        line += space;
        let height = block.lines.len();
        placed.push((line, block));
        line += height;
    }
    placed
}

fn leave_out_what_is_above(mut blocks: Vec<Block>, pointed: Tool, area: Rect) -> Vec<Block> {
    let room = usize::from(area.height).saturating_sub(1);
    while let Some(place) = blocks.iter().position(|block| block.tool == pointed)
        && place > 0
        && blocks[..=place]
            .iter()
            .map(|block| block.lines.len())
            .sum::<usize>()
            > room
    {
        blocks.remove(0);
    }
    blocks
}

pub fn count_tools_above(app: &App, area: Rect) -> usize {
    Tool::OFFERED.len() - place_blocks(app, area).len()
}

pub fn count_tools_below(app: &App, area: Rect) -> usize {
    let height = usize::from(area.height);
    let blocks = place_blocks(app, area).into_iter();
    let is_cut = |(first, block): &(usize, Block)| first + block.lines.len() > height;
    blocks.filter(is_cut).count()
}

fn write_free_space(app: &App) -> Line<'static> {
    let free = match app.overview.free_space {
        FreeSpace::NotAskedYet => text::WORKING.into(),
        FreeSpace::NotKnown => text::NOT_KNOWN.into(),
        FreeSpace::Known(bytes) => app.theme.symbols.write_size(Size::Exact(bytes)),
    };
    Line::from(vec![
        Span::raw(format!(" {FREE_SPACE} ")),
        Span::styled(free, app.theme.palette.size),
    ])
}

fn write_block(app: &App, tool: Tool, area: Rect) -> Block {
    let palette = &app.theme.palette;
    let list = app.list_of(tool);
    let width = usize::from(area.width);
    let mut lines = match &list.phase {
        Phase::NotStarted => vec![write_title(app, tool)],
        Phase::Scanning { awaited, .. } => describe_scan(app, list, awaited.as_deref(), width),
        Phase::Failed(failure) => describe_problem(app, tool, failure, area),
        Phase::Ready => {
            let mut lines = vec![write_title(app, tool)];
            let facts = list_facts(app, list).into_iter();
            lines.extend(facts.map(|fact| write_fact(app, &fact)));
            let room = width.saturating_sub(measure(INDENT));
            lines.extend(count_messages(app, list, room).map(|mut messages| {
                messages.spans.insert(0, Span::raw("  "));
                messages
            }));
            lines
        }
    };
    if tool == app.overview.pointed
        && app.focus == Focus::Panel
        && let Some(title) = lines.first_mut()
    {
        let width_of_the_title = title.width();
        title.push_span(" ".repeat(width.saturating_sub(width_of_the_title)));
        for span in &mut title.spans {
            span.style = span.style.patch(palette.cursor);
        }
    }
    Block { tool, lines }
}

fn write_pointer(app: &App, tool: Tool) -> String {
    let is_pointed = tool == app.overview.pointed;
    let pointer = if is_pointed {
        app.theme.symbols.pointer
    } else {
        " "
    };
    format!("{pointer} ")
}

fn write_title(app: &App, tool: Tool) -> Line<'static> {
    let palette = &app.theme.palette;
    let name = format!("{}{}", write_pointer(app, tool), name_tool(tool));
    Line::from(vec![
        Span::styled(name, palette.title),
        Span::styled(format!("  {}", describe_tool(tool)), palette.faint),
    ])
}

fn describe_scan(
    app: &App,
    list: &ToolList,
    awaited: Option<&str>,
    width: usize,
) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let found = say_count(list.findings.plan.items.len(), "item");
    let spinner = app.choose_frame_of_spinner();
    let looking = format!("{INDENT}{spinner} {} {found}", text::LOOKING);
    let room = width.saturating_sub(measure(&looking) + 3);
    let mut doing = vec![Span::styled(looking, palette.accent)];
    if let Some(awaited) = awaited {
        let awaited = clean_text(awaited.as_ref());
        let awaited = cut_end(&awaited, room, &app.theme.symbols);
        doing.push(Span::styled(format!("  {awaited}"), palette.faint));
    }
    let mut lines = vec![write_title(app, list.tool), Line::from(doing)];
    let facts = list_facts(app, list).into_iter();
    lines.extend(facts.map(|fact| write_fact(app, &fact)));
    lines
}

fn list_facts(app: &App, list: &ToolList) -> Vec<Fact> {
    let palette = &app.theme.palette;
    if !list.is_ready() {
        let last = app.overview.find_last_total(list.tool);
        let last = last.map(|last| Fact {
            label: text::LAST_TIME,
            size: last.size,
            end: say_age(Some(last.at), app.tell_time()),
            style: palette.faint,
        });
        return last.into_iter().collect();
    }
    let could_be_freed = list.could_be_freed;
    vec![
        Fact {
            label: COULD_BE_FREED,
            size: could_be_freed.size,
            end: say_count(could_be_freed.items, "item"),
            style: palette.size,
        },
        Fact {
            label: TICKED,
            size: list.total,
            end: say_count(list.ticks.count(), "item"),
            style: palette.size,
        },
    ]
}

fn write_fact(app: &App, fact: &Fact) -> Line<'static> {
    let lists = Tool::OFFERED.iter().map(|tool| app.list_of(*tool));
    let facts = lists.flat_map(|list| list_facts(app, list));
    let write = |fact: &Fact| app.theme.symbols.write_size(fact.size);
    let width = find_width(facts.map(|fact| write(&fact)));
    let label = fact.label;
    Line::from(vec![
        Span::raw(format!("{INDENT}{label:<WIDTH_OF_A_LABEL$}  ")),
        Span::styled(format!("{:>width$}", write(fact)), fact.style),
        Span::raw(format!("  {}", fact.end)),
    ])
}

fn describe_problem(app: &App, tool: Tool, failure: &Failure, area: Rect) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let title = say_problem(name_tool(tool), failure);
    let title = Line::styled(
        format!("{}{title}", write_pointer(app, tool)),
        palette.danger,
    );
    let sentences = failure.message.lines();
    let message = sentences.flat_map(|line| {
        let line = clean_text(line.as_ref());
        let lines = wrap_with_mark(INDENT, &line, area.width.into(), Style::new());
        lines.into_iter()
    });
    let most = if area.height >= HEIGHT_WITH_LONG_PROBLEMS {
        LINES_OF_A_LONG_PROBLEM
    } else {
        LINES_OF_A_PROBLEM
    };
    let ellipsis = app.theme.symbols.ellipsis;
    let end = format!("{INDENT}{ellipsis} {}", text::ENTER_READS_ALL);
    let end = Line::styled(end, palette.faint);
    let message = keep_first_lines(message.collect(), most, end);
    [title].into_iter().chain(message).collect()
}
