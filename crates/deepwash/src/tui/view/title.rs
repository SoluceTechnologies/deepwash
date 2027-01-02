use deepwash_core::model::Size;
use deepwash_core::sanitize::{clean_text, escape_text};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::dashboard;
use super::fitting::{cut_middle, measure};
use super::page::Page;
use crate::out::wording::Wording;
use crate::out::words::{describe_tool, say_count};
use crate::tui::app::{App, OverlayKind};
use crate::tui::explorer::Place;
use crate::tui::message::{Screen, Stage};
use crate::tui::text;

const SPACE_BEFORE_THE_STATE: usize = 2;
const WIDTH_AROUND_A_PLACE: usize = 4;

pub fn draw_title(app: &App, page: &mut Page, area: Rect) {
    let is_the_state = app.screen == Screen::Status && app.overlay.is_none();
    let state = is_the_state.then(|| dashboard::write_title(app, area.width.into()));
    if let Some(state) = state.flatten() {
        page.put(area, 0, &state);
        return page.put_rule(area, 1);
    }
    let right = write_state_of_the_list(app);
    let width_of_right = right.as_ref().map_or(0, |right| right.width() + 1);
    let room = usize::from(area.width).saturating_sub(width_of_right + SPACE_BEFORE_THE_STATE);
    let mut title = write_place(app, room);
    let description = format!("  {}", describe_screen(app.screen));
    let names_a_place = app.screen == Screen::Analyze && app.explorer.has_a_folder();
    let is_at_home = app.overlay.is_none() && app.stage == Stage::List && !names_a_place;
    if is_at_home && title.width() + measure(&description) <= room {
        title.push_span(Span::styled(description, app.theme.palette.faint));
    }
    page.put(area, 0, &title);
    if let Some(right) = right {
        page.put_right(area, 0, &right);
    }
    page.put_rule(area, 1);
}

fn write_place(app: &App, room: usize) -> Line<'static> {
    let place = match (&app.overlay, app.stage) {
        (Some(overlay), _) => Some(match overlay.kind {
            OverlayKind::Help => "help".into(),
            OverlayKind::Details => "details".into(),
            OverlayKind::Messages => "messages".into(),
        }),
        (None, Stage::List) => name_opened_place(app, room),
        (None, Stage::Review) => Some("review".into()),
        (None, Stage::Confirm) => Some("confirm".into()),
        (None, Stage::Progress) => Some(app.choose_wording().name_the_progress().into()),
        (None, Stage::Result) => Some("result".into()),
    };
    let crumb = app.theme.symbols.crumb;
    let place = place.map_or(String::new(), |place| format!(" {crumb} {place}"));
    let name = app.screen.name();
    Line::from(Span::styled(
        format!(" {name}{place}"),
        app.theme.palette.title,
    ))
}

fn name_opened_place(app: &App, room: usize) -> Option<String> {
    let explorer = &app.explorer;
    if app.screen != Screen::Analyze || !explorer.has_a_folder() {
        return None;
    }
    let folder = match explorer.place {
        Place::Folder => &explorer.page().listing.folder,
        Place::Largest => return Some(text::LARGEST_FILES.into()),
        Place::Oldest => return Some(text::OLDEST_FILES.into()),
    };
    let folder = clean_text(app.shorten_home(&escape_text(folder.as_os_str())).as_ref());
    let around = measure(app.screen.name()) + WIDTH_AROUND_A_PLACE;
    let room = room.saturating_sub(around);
    Some(cut_middle(&folder, room, &app.theme.symbols))
}

fn write_marks_of_the_explorer(app: &App) -> Option<Line<'static>> {
    let marks = &app.explorer.marks;
    let has_something = app.screen == Screen::Analyze && marks.count() > 0;
    has_something.then(|| say_what_is_ticked(app, marks.count(), marks.total))
}

fn say_what_is_ticked(app: &App, count: usize, total: Size) -> Line<'static> {
    Line::from(vec![
        Span::raw(format!("{} selected, ", say_count(count, "item"))),
        Span::styled(app.theme.symbols.write_size(total), app.theme.palette.size),
    ])
}

fn write_state_of_the_list(app: &App) -> Option<Line<'static>> {
    let palette = &app.theme.palette;
    let Some(list) = app.find_list() else {
        return write_marks_of_the_explorer(app);
    };
    if list.is_scanning() {
        let found = list.findings.plan.items.len();
        let found = Wording::of(list.tool).count(found);
        let spinner = app.choose_frame_of_spinner();
        let scanning = format!("{spinner} {} {found}", text::LOOKING);
        return Some(Line::styled(scanning, palette.accent));
    }
    let is_before_the_removal = matches!(app.stage, Stage::List | Stage::Review | Stage::Confirm);
    if !list.is_ready() || !is_before_the_removal {
        return None;
    }
    let wording = Wording::of(list.tool);
    if wording.is_about_tasks() {
        let count = wording.count(list.ticks.count());
        return Some(Line::raw(format!("{count} selected")));
    }
    Some(say_what_is_ticked(app, list.ticks.count(), list.total))
}

fn describe_screen(screen: Screen) -> &'static str {
    match screen.find_tool() {
        Some(tool) => describe_tool(tool),
        None => match screen {
            Screen::Analyze => text::ABOUT_THE_EXPLORER,
            Screen::Status => text::ABOUT_THE_STATE,
            Screen::History => text::ABOUT_HISTORY,
            Screen::Overview
            | Screen::Clean
            | Screen::Docker
            | Screen::Purge
            | Screen::Optimize => text::ABOUT_THE_OVERVIEW,
        },
    }
}
